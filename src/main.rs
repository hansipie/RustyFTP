use anyhow::Result;
use clap::{Parser, Subcommand};

#[macro_use]
mod command_helpers;
mod common;
mod ftp_client;
mod ftp_transfer;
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
            help: _,
        } => {
            let password = rpassword::prompt_password("Password: ")?;
            ftp_client::run_ftp_client(&host, port, &user, &password, secure)?;
        }
        Commands::Sftp { host, port, user, help: _ } => {
            let password = rpassword::prompt_password("Password: ")?;
            sftp_client::run_sftp_client(&host, port, &user, &password)?;
        }
    }

    Ok(())
}
