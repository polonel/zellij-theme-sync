use std::{env,fs::{self,OpenOptions},io::Write};
fn main(){let args:Vec<String>=env::args().skip(1).collect();
    if args==["--version"]{println!("zellij 0.46.1");return}
    if args.iter().any(|a|a=="list-sessions"){
        let list=fs::read_to_string(env::var("ZTS_MOCK_LIST").unwrap()).unwrap();
        if list.is_empty(){eprintln!("No active zellij sessions found.");std::process::exit(1)}
        if args.iter().any(|a| a=="--short") {
            for line in list.lines() {
                println!("{}", line.rsplit_once(" [Created ").map_or(line, |(name, _)| name));
            }
        } else {
            print!("{list}");
        }
        return
    }
    if args.len()==4&&args[0]=="--session"&&args[2]=="action"{
        let mut f=OpenOptions::new().create(true).append(true).open(env::var("ZTS_MOCK_LOG").unwrap()).unwrap();
        writeln!(f,"{} {}",args[1],args[3]).unwrap();
        if args[1]=="hanging"{std::thread::sleep(std::time::Duration::from_secs(2));}
        if args[1]=="failing"{eprintln!("injected failure");std::process::exit(2)}
        return
    }
    std::process::exit(2)
}
