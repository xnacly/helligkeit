use std::{fs, io, path::Path, process};

use clap::Parser;
use device::{Device, IRRELEVANT};

mod cli;
// mod ddc;
mod dev;
mod device;

const RULES: &str = include_str!("../90-helligkeit.rules");

fn die(msg: impl std::fmt::Display) -> ! {
    eprintln!("error: {msg}");
    process::exit(1)
}

struct Helligkeit<'h> {
    args: &'h cli::Cli,
    target: String,
    /// all devices sorted by (class, rank, name), the first one is the
    /// default used when no device argument is given
    devices: Vec<Box<dyn Device>>,
}

impl<'h> Helligkeit<'h> {
    fn new(args: &'h cli::Cli) -> Self {
        let verbose = args.verbose;
        let report = |err: io::Error| {
            if verbose {
                eprintln!("failed to enumerate device: {err}");
            }
        };

        let backlights = dev::backlight()
            .map_err(report)
            .into_iter()
            .flatten()
            .map(|r| r.map(|x| Box::new(x) as Box<dyn Device>));
        let leds = dev::leds()
            .map_err(report)
            .into_iter()
            .flatten()
            .map(|r| r.map(|x| Box::new(x) as Box<dyn Device>));
        // let ddc = helligkeit_ddc::ddc()
        //     .map_err(report)
        //     .into_iter()
        //     .flatten()
        //     .map(|r| r.map(|x| Box::new(x) as Box<dyn Device>));

        let mut devices: Vec<Box<dyn Device>> = backlights
            .chain(leds)
            // .chain(ddc)
            .filter_map(|r| r.map_err(report).ok())
            .collect();
        devices.sort_by_cached_key(|d| device::sort_key(d.as_ref()));

        if verbose {
            for d in &devices {
                let rank = d.rank();
                eprintln!(
                    "{}: {} rank {}{}",
                    d.name(),
                    d.class(),
                    rank,
                    if rank >= IRRELEVANT {
                        ", irrelevant"
                    } else {
                        ""
                    }
                );
            }
        }

        Self {
            args,
            target: args
                .command
                .as_ref()
                .and_then(cli::Action::device)
                .unwrap_or_default()
                .to_owned(),
            devices,
        }
    }

    fn find_device(&self) -> Vec<&Box<dyn Device>> {
        let cli::Cli { like, .. } = &self.args;

        if self.target.is_empty() {
            // irrelevant devices are never picked as default
            self.devices
                .iter()
                .find(|d| d.rank() < IRRELEVANT)
                .map(|d| vec![d])
                .unwrap_or_else(|| {
                    die("no devices found, nothing to fall back to without a device argument")
                })
        } else if *like {
            self.devices
                .iter()
                .filter(|d| d.name().contains(&self.target))
                .collect()
        } else {
            self.devices
                .iter()
                .find(|d| d.name() == self.target)
                .map(|d| vec![d])
                .unwrap_or_default()
        }
    }

    fn info(&self) {
        let found = self.find_device();
        if found.is_empty() {
            die(format!("device {:?} not found", self.target));
        }

        found.iter().for_each(|d| println!("{d}"))
    }

    fn get(&self) {
        let found = self.find_device();
        if found.is_empty() {
            die(format!("device {:?} not found", self.target));
        }

        let named = found.len() > 1;
        for dev in found {
            let brightness = dev.get().unwrap_or_else(|err| {
                die(format!(
                    "failed to query brightness of '{}': {}",
                    dev.name(),
                    err,
                ))
            });

            // prefix with the name if -l matched more than one device
            if named {
                println!("{}: {}", dev.name(), brightness)
            } else {
                println!("{}", brightness)
            }
        }
    }

    fn list(&self) {
        let relevant = |d: &&Box<dyn Device>| self.args.verbose || d.rank() < IRRELEVANT;

        self.devices
            .iter()
            .filter(relevant)
            .for_each(|d| println!("{d}"));

        let hidden = self.devices.iter().filter(|d| !relevant(d)).count();
        if hidden > 0 {
            eprintln!("{hidden} possibly irrelevant devices hidden, use --verbose/-v to see all");
        }
    }

    fn set(&self, adjust: cli::Adjust) {
        let found = self.find_device();
        if found.is_empty() {
            die(format!("device {:?} not found", self.target));
        }

        for dev in found {
            let fail = |err: io::Error| -> ! {
                die(format!(
                    "failed to set brightness of '{}' (max={}) to '{}': {}",
                    dev.name(),
                    dev.max().map(|m| m.to_string()).unwrap_or_default(),
                    adjust,
                    err,
                ))
            };

            let max = dev.max().unwrap_or_else(|err| fail(err));
            let current = if adjust.is_relative() {
                dev.get().unwrap_or_else(|err| fail(err))
            } else {
                0
            };

            if let Err(err) = dev.set(adjust.resolve(current, max)) {
                fail(err)
            }
        }
    }

    pub fn doc(self, print_rules: bool) {
        if print_rules {
            print!("{RULES}");
            return;
        }

        let rules: [(&str, &dyn Fn() -> io::Result<bool>); _] = [
            ("udev", &|| -> io::Result<bool> {
                for dir in ["/etc/udev/rules.d", "/usr/lib/udev/rules.d"] {
                    let path = Path::new(dir).join("90-helligkeit.rules");
                    if let Ok(installed) = fs::read_to_string(&path) {
                        if installed == RULES {
                            println!("  ok   {}", path.display());
                            return Ok(true);
                        }
                        println!("  fail {} differs from the embedded rules", path.display());
                        println!(
                            "       fix: helligkeit doctor -p | sudo tee {}",
                            path.display()
                        );
                        return Ok(false);
                    }

                    if Path::new(dir).join("90-brightnessctl.rules").exists() {
                        println!("  ok   {dir}/90-brightnessctl.rules, has no rule for /dev/i2c-*");
                        return Ok(true);
                    }
                }

                println!("  fail 90-helligkeit.rules not installed");
                println!(
                    "       fix: helligkeit doctor -p | sudo tee /etc/udev/rules.d/90-helligkeit.rules"
                );
                println!("            sudo udevadm trigger --action=add");
                Ok(false)
            }),
            ("groups", &|| -> io::Result<bool> {
                let user =
                    std::env::var("USER").map_err(|e| io::Error::other(format!("$USER: {e}")))?;
                let system_groups = fs::read_to_string("/etc/group")?;
                let user_group_ids: Vec<_> = fs::read_to_string("/proc/self/status")?
                    .lines()
                    .find(|&line| line.starts_with("Groups"))
                    .and_then(|line| line.split(":").last())
                    .ok_or(io::Error::other("no Groups in /proc/self/status"))?
                    .split_whitespace()
                    .map(String::from)
                    .collect();

                let mut ok = true;
                for name in ["video", "input"] {
                    // name:password:id:member,member
                    let group = system_groups
                        .lines()
                        .map(|l| l.split(':').collect::<Vec<_>>())
                        .find(|g| g.first() == Some(&name));
                    let Some([_, _, id, members]) = group.as_deref() else {
                        println!("  fail {name}: group does not exist");
                        ok = false;
                        continue;
                    };

                    if user_group_ids.iter().any(|g| g == id) {
                        println!("  ok   {name}");
                    } else if members.split(',').any(|m| m == user) {
                        println!("  fail {name}: {user} is in the group, but this session is not");
                        println!("       fix: log out and back in, or `newgrp {name}`");
                        ok = false;
                    } else {
                        println!("  fail {name}: {user} is not in the group");
                        println!("       fix: sudo usermod -aG {name} {user}");
                        ok = false;
                    }
                }

                Ok(ok)
            }),
            ("backlights & leds", &|| -> io::Result<bool> {
                let mut ok = true;
                for d in &self.devices {
                    let dir = match d.class() {
                        device::Class::Backlight => dev::BACKLIGHT,
                        device::Class::Led => dev::LED,
                        device::Class::Ddc => continue,
                    };

                    // only open, writing to a led would drop its trigger
                    let path = Path::new(dir).join(d.name()).join("brightness");
                    if let Err(e) = fs::OpenOptions::new().write(true).open(&path) {
                        println!("  fail {}: {e}", path.display());
                        ok = false;
                    }
                }

                if ok {
                    println!("  ok   all {} writable", self.devices.len());
                }
                Ok(ok)
            }),
            ("i2c", &|| -> io::Result<bool> {
                if Path::new("/sys/module/i2c_dev").exists() {
                    println!("  ok   i2c-dev loaded");
                    return Ok(true);
                }

                println!("  fail i2c-dev not loaded");
                println!("       fix: sudo modprobe i2c-dev");
                println!("            echo i2c-dev | sudo tee /etc/modules-load.d/i2c-dev.conf");
                Ok(false)
            }),
            ("ddc", &|| -> io::Result<bool> {
                let mut ok = true;
                for path in fs::read_dir("/sys/class/drm")?
                    .flatten()
                    .filter_map(|f| fs::read_link(f.path().join("ddc")).ok())
                    .filter_map(|l| l.file_name().map(|n| Path::new("/dev").join(n)))
                {
                    match fs::OpenOptions::new().read(true).write(true).open(&path) {
                        Ok(_) => println!("  ok   {}", path.display()),
                        Err(e) => {
                            println!("  fail {}: {e}", path.display());
                            ok = false;
                        }
                    }
                }

                Ok(ok)
            }),
        ];

        let mut failed = false;
        for (i, rule) in rules.iter().enumerate() {
            if self.args.verbose {
                eprintln!("running rule#{i}@{}", rule.0);
            }

            println!("{}", rule.0);
            match rule.1() {
                Ok(ok) => failed |= !ok,
                Err(e) => {
                    println!("  fail could not run check: {e}");
                    failed = true;
                }
            }
        }

        if failed {
            process::exit(1);
        }
    }

    pub fn run(self) {
        let Some(cmd) = &self.args.command else {
            self.get();
            return;
        };

        match cmd {
            cli::Action::List => self.list(),
            cli::Action::Info { .. } => self.info(),
            cli::Action::Get { .. } => self.get(),
            cli::Action::Set { value, .. } => self.set(*value),
            cli::Action::Doctor { print_rules } => self.doc(*print_rules),
        }
    }
}

fn main() {
    let args = cli::Cli::parse();
    Helligkeit::new(&args).run();
}
