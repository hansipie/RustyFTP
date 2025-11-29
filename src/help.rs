use owo_colors::OwoColorize;

/// Print detailed help for a specific FTP command
pub fn print_ftp_command_help(command: &str) {
    match command {
        "ls" | "list" => {
            println!("{}", "ls - List directory contents".bold());
            println!();
            println!("{}", "SYNOPSIS".bold());
            println!("  ls [-l] [-S|-t] [path]");
            println!();
            println!("{}", "DESCRIPTION".bold());
            println!("  List files and directories in the current or specified directory.");
            println!();
            println!("{}", "OPTIONS".bold());
            println!("  -l        Display detailed format (permissions, size, owner, date)");
            println!("  -S        Sort by file size (largest first)");
            println!("  -t        Sort by modification time (most recent first)");
            println!("  [path]    Directory to list (default: current directory)");
            println!();
            println!("{}", "EXAMPLES".bold());
            println!("  ls              List files in current directory (simple format)");
            println!("  ls -l           List files in detailed format");
            println!("  ls -lS          Detailed listing sorted by size");
            println!("  ls -lt /tmp     Detailed listing of /tmp sorted by time");
            println!();
            println!("{}", "ALIASES".bold());
            println!("  list");
        }
        "cd" => {
            println!("{}", "cd - Change directory".bold());
            println!();
            println!("{}", "SYNOPSIS".bold());
            println!("  cd <directory>");
            println!();
            println!("{}", "DESCRIPTION".bold());
            println!("  Change the current remote working directory.");
            println!();
            println!("{}", "EXAMPLES".bold());
            println!("  cd /home/user      Change to /home/user");
            println!("  cd ..              Go up one directory level");
            println!("  cd subdir          Change to subdirectory of current directory");
        }
        "get" | "download" => {
            println!("{}", "get - Download file from server".bold());
            println!();
            println!("{}", "SYNOPSIS".bold());
            println!("  get <remote_file> [local_file] [&]");
            println!();
            println!("{}", "DESCRIPTION".bold());
            println!("  Download a file from the remote server to the local machine.");
            println!("  If local_file is not specified, uses the same name as remote_file.");
            println!();
            println!("{}", "OPTIONS".bold());
            println!("  <remote_file>  Remote file to download");
            println!("  [local_file]   Local destination path (optional)");
            println!("  &              Run transfer in background (optional)");
            println!();
            println!("{}", "DURING TRANSFER".bold());
            println!("  ESC            Cancel the transfer");
            println!("  Ctrl+B         Move transfer to background and resume from current position");
            println!();
            println!("{}", "EXAMPLES".bold());
            println!("  get file.txt                  Download file.txt to current directory");
            println!("  get remote.txt local.txt      Download to different name");
            println!("  get largefile.zip &           Start background download");
            println!();
            println!("{}", "ALIASES".bold());
            println!("  download");
        }
        "put" | "upload" => {
            println!("{}", "put - Upload file to server".bold());
            println!();
            println!("{}", "SYNOPSIS".bold());
            println!("  put <local_file> [remote_file] [&]");
            println!();
            println!("{}", "DESCRIPTION".bold());
            println!("  Upload a file from the local machine to the remote server.");
            println!("  If remote_file is not specified, uses the same name as local_file.");
            println!();
            println!("{}", "OPTIONS".bold());
            println!("  <local_file>   Local file to upload");
            println!("  [remote_file]  Remote destination path (optional)");
            println!("  &              Run transfer in background (optional)");
            println!();
            println!("{}", "DURING TRANSFER".bold());
            println!("  ESC            Cancel the transfer");
            println!("  Ctrl+B         Move transfer to background and resume from current position");
            println!();
            println!("{}", "EXAMPLES".bold());
            println!("  put file.txt                  Upload file.txt to current directory");
            println!("  put local.txt remote.txt      Upload with different name");
            println!("  put largefile.zip &           Start background upload");
            println!();
            println!("{}", "ALIASES".bold());
            println!("  upload");
        }
        "delete" | "rm" => {
            println!("{}", "delete - Delete remote file".bold());
            println!();
            println!("{}", "SYNOPSIS".bold());
            println!("  delete <file>");
            println!();
            println!("{}", "DESCRIPTION".bold());
            println!("  Delete a file on the remote server.");
            println!();
            println!("{}", "WARNING".bold().red());
            println!("  This operation cannot be undone!");
            println!();
            println!("{}", "EXAMPLES".bold());
            println!("  delete old_file.txt");
            println!();
            println!("{}", "ALIASES".bold());
            println!("  rm");
        }
        "mkdir" => {
            println!("{}", "mkdir - Create directory".bold());
            println!();
            println!("{}", "SYNOPSIS".bold());
            println!("  mkdir <directory>");
            println!();
            println!("{}", "DESCRIPTION".bold());
            println!("  Create a new directory on the remote server.");
            println!();
            println!("{}", "EXAMPLES".bold());
            println!("  mkdir newdir           Create directory in current location");
            println!("  mkdir /home/user/test  Create directory at absolute path");
        }
        "rmdir" => {
            println!("{}", "rmdir - Remove directory".bold());
            println!();
            println!("{}", "SYNOPSIS".bold());
            println!("  rmdir <directory>");
            println!();
            println!("{}", "DESCRIPTION".bold());
            println!("  Remove an empty directory on the remote server.");
            println!();
            println!("{}", "NOTE".bold());
            println!("  The directory must be empty. Use 'delete' for files.");
            println!();
            println!("{}", "EXAMPLES".bold());
            println!("  rmdir olddir");
        }
        "rename" | "mv" => {
            println!("{}", "rename - Rename or move file/directory".bold());
            println!();
            println!("{}", "SYNOPSIS".bold());
            println!("  rename <old_name> <new_name>");
            println!();
            println!("{}", "DESCRIPTION".bold());
            println!("  Rename a file or directory, or move it to a different location.");
            println!();
            println!("{}", "EXAMPLES".bold());
            println!("  rename old.txt new.txt         Rename file");
            println!("  rename dir1 dir2               Rename directory");
            println!("  rename file.txt /tmp/file.txt  Move file to different location");
            println!();
            println!("{}", "ALIASES".bold());
            println!("  mv");
        }
        "jobs" => {
            println!("{}", "jobs - Manage background transfers".bold());
            println!();
            println!("{}", "SYNOPSIS".bold());
            println!("  jobs [transfer_id]");
            println!();
            println!("{}", "DESCRIPTION".bold());
            println!("  List all background transfers or show details for a specific transfer.");
            println!();
            println!("{}", "EXAMPLES".bold());
            println!("  jobs         List all transfers");
            println!("  jobs 1       Show details for transfer #1");
            println!();
            println!("{}", "SEE ALSO".bold());
            println!("  cancel, clear-jobs");
        }
        "cancel" => {
            println!("{}", "cancel - Cancel background transfer".bold());
            println!();
            println!("{}", "SYNOPSIS".bold());
            println!("  cancel <transfer_id>");
            println!();
            println!("{}", "DESCRIPTION".bold());
            println!("  Cancel a running or queued background transfer.");
            println!();
            println!("{}", "EXAMPLES".bold());
            println!("  cancel 1     Cancel transfer #1");
            println!();
            println!("{}", "SEE ALSO".bold());
            println!("  jobs, clear-jobs");
        }
        "clear-jobs" => {
            println!("{}", "clear-jobs - Clear completed transfers".bold());
            println!();
            println!("{}", "SYNOPSIS".bold());
            println!("  clear-jobs");
            println!();
            println!("{}", "DESCRIPTION".bold());
            println!("  Remove all completed transfers from the job history.");
            println!();
            println!("{}", "SEE ALSO".bold());
            println!("  jobs, cancel");
        }
        "lcd" => {
            println!("{}", "lcd - Change local directory".bold());
            println!();
            println!("{}", "SYNOPSIS".bold());
            println!("  lcd <directory>");
            println!();
            println!("{}", "DESCRIPTION".bold());
            println!("  Change the current local working directory.");
            println!();
            println!("{}", "EXAMPLES".bold());
            println!("  lcd /tmp           Change to /tmp");
            println!("  lcd ..             Go up one directory level");
            println!();
            println!("{}", "SEE ALSO".bold());
            println!("  lpwd, lls");
        }
        "lpwd" => {
            println!("{}", "lpwd - Print local working directory".bold());
            println!();
            println!("{}", "SYNOPSIS".bold());
            println!("  lpwd");
            println!();
            println!("{}", "DESCRIPTION".bold());
            println!("  Display the current local working directory.");
            println!();
            println!("{}", "SEE ALSO".bold());
            println!("  lcd, lls");
        }
        "lls" => {
            println!("{}", "lls - List local files".bold());
            println!();
            println!("{}", "SYNOPSIS".bold());
            println!("  lls [path]");
            println!();
            println!("{}", "DESCRIPTION".bold());
            println!("  List files in the current local directory or specified path.");
            println!();
            println!("{}", "EXAMPLES".bold());
            println!("  lls         List files in current local directory");
            println!("  lls /tmp    List files in /tmp");
            println!();
            println!("{}", "SEE ALSO".bold());
            println!("  lcd, lpwd");
        }
        "pwd" => {
            println!("{}", "pwd - Print working directory".bold());
            println!();
            println!("{}", "SYNOPSIS".bold());
            println!("  pwd");
            println!();
            println!("{}", "DESCRIPTION".bold());
            println!("  Display the current remote working directory.");
        }
        "save-connection" => {
            println!("{}", "save-connection - Save current connection".bold());
            println!();
            println!("{}", "SYNOPSIS".bold());
            println!("  save-connection <name> [description]");
            println!();
            println!("{}", "DESCRIPTION".bold());
            println!("  Save the current connection settings for quick access later.");
            println!("  The password is NOT saved for security reasons.");
            println!();
            println!("{}", "PARAMETERS".bold());
            println!("  <name>          Unique name for this connection");
            println!("  [description]   Optional description (can contain spaces)");
            println!();
            println!("{}", "EXAMPLES".bold());
            println!("  save-connection myserver");
            println!("  save-connection work Production FTP server");
            println!();
            println!("{}", "USAGE".bold());
            println!("  After saving, connect using:");
            println!("    rustyftp connect <name>");
            println!();
            println!("  List all saved connections:");
            println!("    rustyftp list-connections");
            println!();
            println!("{}", "SEE ALSO".bold());
            println!("  delete-connection");
        }
        "delete-connection" => {
            println!("{}", "delete-connection - Delete saved connection".bold());
            println!();
            println!("{}", "SYNOPSIS".bold());
            println!("  delete-connection <name>");
            println!();
            println!("{}", "DESCRIPTION".bold());
            println!("  Delete a previously saved connection from the configuration.");
            println!("  This action requires confirmation before deleting.");
            println!();
            println!("{}", "PARAMETERS".bold());
            println!("  <name>          Name of the connection to delete");
            println!();
            println!("{}", "EXAMPLES".bold());
            println!("  delete-connection myserver");
            println!("  delete-connection work");
            println!();
            println!("{}", "NOTE".bold());
            println!("  You can also delete connections from the command line:");
            println!("    rustyftp remove-connection <name>");
            println!();
            println!("{}", "SEE ALSO".bold());
            println!("  save-connection");
        }
        "quit" | "exit" | "bye" => {
            println!("{}", "quit - Exit the FTP client".bold());
            println!();
            println!("{}", "SYNOPSIS".bold());
            println!("  quit");
            println!();
            println!("{}", "DESCRIPTION".bold());
            println!("  Disconnect from the server and exit the program.");
            println!();
            println!("{}", "ALIASES".bold());
            println!("  exit, bye");
        }
        "verbose" => {
            println!("{}", "Verbose Mode - Detailed Protocol Logging".bold());
            println!();
            println!("{}", "DESCRIPTION".bold());
            println!("  Verbose mode displays detailed information about FTP/SFTP protocol");
            println!("  commands and server responses. This is useful for debugging connection");
            println!("  issues or understanding what's happening behind the scenes.");
            println!();
            println!("{}", "ENABLING VERBOSE MODE".bold());
            println!("  Use the -v or --verbose flag when starting RustyFTP:");
            println!();
            println!("  # FTP with verbose mode");
            println!("  rustyftp ftp --host server.com --user username -v");
            println!();
            println!("  # SFTP with verbose mode");
            println!("  rustyftp sftp --host server.com --user username -v");
            println!();
            println!("  # Saved connection with verbose mode");
            println!("  rustyftp connect myserver -v");
            println!();
            println!("{}", "VERBOSE OUTPUT".bold());
            println!("  {} - General information messages", "[VERBOSE] [INFO]".blue());
            println!("  {} - Commands sent to server", "[VERBOSE] >>>".cyan());
            println!("  {} - Responses from server", "[VERBOSE] <<<".yellow());
            println!("  {} - Error messages", "[VERBOSE] [ERROR]".red());
            println!();
            println!("{}", "EXAMPLES OF VERBOSE OUTPUT".bold());
            println!("  [VERBOSE] [INFO] Initiating FTP connection to server.com:21");
            println!("  [VERBOSE] >>> Setting binary transfer mode");
            println!("  [VERBOSE] <<< Binary mode set");
            println!("  [VERBOSE] >>> PWD");
            println!("  [VERBOSE] <<< Current directory: /home/user");
            println!("  [VERBOSE] >>> LIST .");
            println!("  [VERBOSE] <<< Received 15 entries");
            println!();
            println!("{}", "USE CASES".bold());
            println!("  - Debugging connection issues");
            println!("  - Understanding server behavior");
            println!("  - Learning FTP/SFTP protocol details");
            println!("  - Troubleshooting transfer problems");
            println!("  - Monitoring command execution");
        }
        _ => {
            eprintln!("{}", format!("No help available for command: {}", command).yellow());
            println!();
            println!("Type 'help' to see all available commands.");
            println!("Try 'help verbose' for information about verbose mode.");
        }
    }
}

/// Print detailed help for a specific SFTP command
pub fn print_sftp_command_help(command: &str) {
    match command {
        "stat" => {
            println!("{}", "stat - Show file statistics".bold());
            println!();
            println!("{}", "SYNOPSIS".bold());
            println!("  stat <file>");
            println!();
            println!("{}", "DESCRIPTION".bold());
            println!("  Display detailed information about a file or directory, including");
            println!("  size, permissions, owner, group, and modification time.");
            println!();
            println!("{}", "EXAMPLES".bold());
            println!("  stat file.txt      Show stats for file.txt");
            println!("  stat /home/user    Show stats for directory");
        }
        _ => {
            // For other commands, use the FTP help (since they're mostly the same)
            print_ftp_command_help(command);
        }
    }
}
