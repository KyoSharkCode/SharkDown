//! A pretend yt-dlp for the tests: it answers like yt-dlp just enough (version,
//! information, progress, pauses, errors) without touching the internet.
//!
//! What it does depends on the link: `fail`, `slow`, `playlist` or `pause`
//! anywhere in it. If `SHARKDOWN_MOCK_ARGS` names a file, it writes the arguments
//! it received there, one per line. If `SHARKDOWN_MOCK_DIRECTORIO` names a file, it
//! writes the folder it was started in there.

use std::io::Write;
use std::path::PathBuf;
use std::time::Duration;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(file) = std::env::var_os("SHARKDOWN_MOCK_ARGS") {
        let _ = std::fs::write(file, args.join("\n"));
    }
    if let (Some(file), Ok(dir)) = (std::env::var_os("SHARKDOWN_MOCK_DIRECTORIO"), std::env::current_dir()) {
        let _ = std::fs::write(file, dir.display().to_string());
    }
    if args.iter().any(|a| a == "--version") {
        println!("2099.01.01");
        return;
    }
    let url = args.last().cloned().unwrap_or_default();
    let option = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();

    if args.iter().any(|a| a == "--dump-single-json") {
        if url.contains("fail") {
            eprintln!("ERROR: [youtube] abc: Video unavailable");
            std::process::exit(1);
        }
        if url.contains("slow") {
            std::thread::sleep(Duration::from_secs(30));
        }
        if url.contains("shorts") {
            // A vertical video: 1080×1920 is 1080p.
            println!(
                r#"{{"title":"Short de prueba","uploader":"Canal Demo","duration":30,"formats":[{{"vcodec":"avc1","width":1080,"height":1920}},{{"vcodec":"avc1","width":720,"height":1280}},{{"vcodec":"vp09","width":480,"height":854}},{{"vcodec":"none"}}]}}"#
            );
        } else if url.contains("playlist") {
            println!(r#"{{"_type":"playlist","title":"Lista de prueba","uploader":"Kyo","entries":[{{"thumbnails":[{{"url":"https://example.invalid/a.jpg"}}]}},{{}},{{}}]}}"#);
        } else {
            println!(
                r#"{{"title":"Tráiler de prueba ñ","uploader":"Canal Demo","duration":125,"thumbnail":"https://example.invalid/t.jpg","formats":[{{"vcodec":"avc1","height":1080}},{{"vcodec":"vp09","height":2160}},{{"vcodec":"avc1","height":720}},{{"vcodec":"none"}}]}}"#
            );
        }
        return;
    }

    if url.contains("fail") {
        eprintln!("WARNING: [youtube] algo");
        eprintln!("ERROR: [youtube] abc: Sign in to confirm you’re not a bot. Use --cookies-from-browser");
        std::process::exit(1);
    }
    let folder = PathBuf::from(option("-P").unwrap_or_else(|| ".".into()));
    let audio = args.iter().any(|a| a == "-x");
    let items = if url.contains("playlist") { 2 } else { 1 };
    let step = Duration::from_millis(if url.contains("slow") { 400 } else { 10 });
    let mut out = std::io::stdout();
    for item in 1..=items {
        if items > 1 {
            let _ = writeln!(out, "[download] Downloading item {item} of {items}");
        }
        if url.contains("pause") {
            let _ = writeln!(out, "[download] Sleeping 42.00 seconds as required by the site...");
            let _ = out.flush();
            // The pause is short so the tests run fast; longer to look at it in the window.
            let pause = std::env::var("SHARKDOWN_MOCK_PAUSA_MS").ok().and_then(|ms| ms.parse().ok()).unwrap_or(800);
            std::thread::sleep(Duration::from_millis(pause));
        }
        let _ = writeln!(out, "[info] abc: Downloading 1 format(s): {}", if audio { "251" } else { "399+251" });
        let streams = if audio { 1 } else { 2 };
        for stream in 1..=streams {
            let _ = writeln!(out, "[download] Destination: {}", folder.join(format!("Tráiler de prueba ñ.f{stream}.mp4")).display());
            for percent in (0..=100).step_by(20) {
                let _ = writeln!(out, "SDP|{}|100000|NA|2000000|{}", percent * 1000, (100 - percent) / 20);
                let _ = out.flush();
                std::thread::sleep(step);
            }
        }
        let _ = writeln!(out, "SDPP|Merger|started");
        let file = if items > 1 {
            folder.join("Lista de prueba").join(format!("{item:03} - Tráiler.mp4"))
        } else {
            folder.join("Tráiler de prueba ñ.mp4")
        };
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, "video falso").unwrap();
        let _ = writeln!(out, "SDFILE|{}", file.display());
        let _ = out.flush();
    }
}
