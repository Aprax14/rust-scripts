use clap::Parser;
use jiff::civil::Date;
use std::fs;
use std::path::PathBuf;

#[derive(Parser)]
#[command(about = "Filter ICS calendar events by start date")]
struct Args {
    /// Input ICS file
    input: PathBuf,

    /// Keep only events on or after this date (format: YYYY-MM-DD)
    #[arg(short, long)]
    from: String,

    /// Output file (default: <input>_filtered.ics)
    #[arg(short, long)]
    output: Option<PathBuf>,
}

fn main() {
    let args = Args::parse();

    let cutoff: Date = args.from.parse().unwrap_or_else(|_| {
        eprintln!(
            "Error: invalid date format '{}', expected YYYY-MM-DD",
            args.from
        );
        std::process::exit(1);
    });

    let output_path = args.output.unwrap_or_else(|| {
        let stem = args.input.file_stem().unwrap_or_default().to_string_lossy();
        args.input.with_file_name(format!("{stem}_filtered.ics"))
    });

    let content = fs::read_to_string(&args.input).unwrap_or_else(|e| {
        eprintln!("Error: failed to read '{}': {e}", args.input.display());
        std::process::exit(1);
    });

    let (filtered, kept, removed) = filter_ics(&content, cutoff);

    fs::write(&output_path, filtered).unwrap_or_else(|e| {
        eprintln!("Error: failed to write '{}': {e}", output_path.display());
        std::process::exit(1);
    });

    println!("Done!");
    println!("  Events kept:     {kept}");
    println!("  Events removed:  {removed}");
    println!("  Output saved to: {}", output_path.display());
}

/// Extracts and parses the date from a DTSTART line, handling formats:
///   DTSTART:20260101T090000Z
///   DTSTART;TZID=Europe/Rome:20260101T090000
///   DTSTART;VALUE=DATE:20260101
fn extract_date(line: &str) -> Option<Date> {
    let value = line.rfind(':').map(|i| &line[i + 1..])?;
    if value.len() < 8 {
        return None;
    }
    Date::strptime("%Y%m%d", &value[..8]).ok()
}

fn filter_ics(content: &str, cutoff: Date) -> (String, usize, usize) {
    let mut output = String::with_capacity(content.len());
    let mut current_event = String::new();
    let mut in_vevent = false;
    let mut event_date: Option<Date> = None;
    let mut kept = 0usize;
    let mut removed = 0usize;

    for line in content.lines() {
        if line == "BEGIN:VEVENT" {
            in_vevent = true;
            current_event.clear();
            event_date = None;
            current_event.push_str(line);
            current_event.push_str("\r\n");
        } else if line == "END:VEVENT" {
            current_event.push_str(line);
            current_event.push_str("\r\n");
            in_vevent = false;

            let keep = event_date.is_some_and(|d| d >= cutoff);
            if keep {
                output.push_str(&current_event);
                kept += 1;
            } else {
                removed += 1;
            }
            current_event.clear();
        } else if in_vevent {
            if line.starts_with("DTSTART") && event_date.is_none() {
                event_date = extract_date(line);
            }
            current_event.push_str(line);
            current_event.push_str("\r\n");
        } else {
            // calendar header, VTIMEZONE blocks, etc. — always kept
            output.push_str(line);
            output.push_str("\r\n");
        }
    }

    (output, kept, removed)
}
