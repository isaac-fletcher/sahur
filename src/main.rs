//! sahur.exe — mode dispatch (buddy / deploy / deploy-system / stop).
//! All logic lives in the `sahur` crate lib so the DLL payload shares it.

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--stop") {
        let _ = std::fs::write(sahur::KILL_FILE, "die\n");
        println!("kill file written: {}", sahur::KILL_FILE);
        return;
    }
    if args.iter().any(|a| a == "--deploy-system") {
        unsafe { sahur::run_deploy_system(); }
        return;
    }
    if args.iter().any(|a| a == "--deploy") {
        unsafe { sahur::run_deploy(); }
        return;
    }
    unsafe { sahur::run_swarm(); }
}
