//! RustyFTP - A modern FTP/SFTP client written in Rust
//!
//! This application provides secure and efficient file transfer capabilities
//! via FTP, FTPS, and SFTP protocols.

#![warn(clippy::unwrap_used)]
#![warn(clippy::expect_used)]

use anyhow::Result;
use clap::{Parser, Subcommand};
use zeroize::Zeroizing;

#[macro_use]
mod command_helpers;
#[macro_use]
mod mutex_utils;
#[macro_use]
mod verbose;
mod banner;
mod bookmarks;
mod common;
mod ftp_client;
mod ftp_transfer;
mod help;
mod listing;
mod pattern;
mod sftp_client;
mod sftp_transfer;
mod transfer_manager;

#[derive(Parser)]
#[command(name = "rustyftp")]
#[command(about = "A command-line FTP/SFTP client", long_about = None)]
#[command(disable_help_flag = true)]
struct Cli {
    #[command(subcommand)]
    command: Commands,

    /// Print help information
    #[arg(short = '?', long = "help", action = clap::ArgAction::Help)]
    help: Option<bool>,
}

#[derive(Subcommand)]
enum Commands {
    /// Connect using FTP protocol
    #[command(disable_help_flag = true)]
    Ftp {
        /// Server hostname or IP
        #[arg(short, long)]
        host: String,

        /// Port number (default: 21)
        #[arg(short, long, default_value = "21")]
        port: u16,

        /// Username
        #[arg(short, long)]
        user: String,

        /// Use secure FTP (FTPS)
        #[arg(short, long)]
        secure: bool,

        /// Enable verbose mode (show detailed protocol messages)
        #[arg(short, long)]
        verbose: bool,

        /// Print help information
        #[arg(short = '?', long = "help", action = clap::ArgAction::Help)]
        help: Option<bool>,
    },
    /// Connect using SFTP protocol
    #[command(disable_help_flag = true)]
    Sftp {
        /// Server hostname or IP
        #[arg(short, long)]
        host: String,

        /// Port number (default: 22)
        #[arg(short, long, default_value = "22")]
        port: u16,

        /// Username
        #[arg(short, long)]
        user: String,

        /// Enable verbose mode (show detailed protocol messages)
        #[arg(short, long)]
        verbose: bool,

        /// Print help information
        #[arg(short = '?', long = "help", action = clap::ArgAction::Help)]
        help: Option<bool>,
    },
    /// Connect using a saved connection
    #[command(disable_help_flag = true)]
    Connect {
        /// Name of the saved connection
        name: String,

        /// Enable verbose mode (show detailed protocol messages)
        #[arg(short, long)]
        verbose: bool,

        /// Print help information
        #[arg(short = '?', long = "help", action = clap::ArgAction::Help)]
        help: Option<bool>,
    },
    /// List all saved connections
    #[command(name = "list-connections", disable_help_flag = true)]
    ListConnections {
        /// Print help information
        #[arg(short = '?', long = "help", action = clap::ArgAction::Help)]
        help: Option<bool>,
    },
    /// Remove a saved connection
    #[command(name = "remove-connection", disable_help_flag = true)]
    RemoveConnection {
        /// Name of the connection to remove
        name: String,

        /// Print help information
        #[arg(short = '?', long = "help", action = clap::ArgAction::Help)]
        help: Option<bool>,
    },
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    match cli.command {
        Commands::Ftp {
            host,
            port,
            user,
            secure,
            verbose,
            help: _,
        } => {
            let password = Zeroizing::new(rpassword::prompt_password("Password: ")?);
            ftp_client::run_ftp_client(&host, port, &user, &password, secure, verbose)?;
        }
        Commands::Sftp { host, port, user, verbose, help: _ } => {
            let password = Zeroizing::new(rpassword::prompt_password("Password: ")?);
            sftp_client::run_sftp_client(&host, port, &user, &password, verbose)?;
        }
        Commands::Connect { name, verbose, help: _ } => {
            use bookmarks::{ConnectionsConfig, Protocol};
            use owo_colors::OwoColorize;

            let config = ConnectionsConfig::load()?;

            if let Some(conn) = config.get_connection(&name) {
                println!("Connecting to {} ({}://{}:{})...",
                    name.cyan(),
                    conn.protocol,
                    conn.host,
                    conn.port
                );

                let password = Zeroizing::new(rpassword::prompt_password(&format!("Password for {}: ", conn.user))?);

                match conn.protocol {
                    Protocol::Ftp => {
                        ftp_client::run_ftp_client(&conn.host, conn.port, &conn.user, &password, false, verbose)?;
                    }
                    Protocol::Ftps => {
                        ftp_client::run_ftp_client(&conn.host, conn.port, &conn.user, &password, true, verbose)?;
                    }
                    Protocol::Sftp => {
                        sftp_client::run_sftp_client(&conn.host, conn.port, &conn.user, &password, verbose)?;
                    }
                }
            } else {
                eprintln!("{}", format!("Connection '{}' not found", name).red());
                eprintln!("Use 'rustyftp list-connections' to see available connections");
                std::process::exit(1);
            }
        }
        Commands::ListConnections { help: _ } => {
            use bookmarks::ConnectionsConfig;
            use owo_colors::OwoColorize;

            let config = ConnectionsConfig::load()?;
            let names = config.list_names();

            if names.is_empty() {
                println!("{}", "No saved connections found.".yellow());
                println!();
                println!("Save a connection using the 'save-connection' command in the REPL:");
                println!("  ftp> save-connection myserver");
            } else {
                println!("{}", "Saved connections:".bold());
                println!();

                for name in names {
                    if let Some(conn) = config.get_connection(name) {
                        print!("  {} ", name.cyan().bold());
                        print!("- {}://{}@{}:{}",
                            conn.protocol.to_string().dimmed(),
                            conn.user.dimmed(),
                            conn.host,
                            conn.port.to_string().dimmed()
                        );
                        if let Some(desc) = &conn.description {
                            print!(" ({})", desc.italic());
                        }
                        println!();
                    }
                }

                println!();
                println!("Connect using: {}", "rustyftp connect <name>".green());
            }
        }
        Commands::RemoveConnection { name, help: _ } => {
            use bookmarks::ConnectionsConfig;
            use owo_colors::OwoColorize;

            let mut config = ConnectionsConfig::load()?;

            if config.remove_connection(&name) {
                config.save()?;
                println!("{}", format!("Connection '{}' removed successfully", name).green());
            } else {
                eprintln!("{}", format!("Connection '{}' not found", name).red());
                std::process::exit(1);
            }
        }
    }

    Ok(())
}
