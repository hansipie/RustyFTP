# Experience Report: One Week to Develop an FTP/FTPS/SFTP Client in Rust with AI Assistance

## Context

The goal of this project, completed in November 2025, was to evaluate to what extent AI tools ("vibe coding" / code generation) can assist a senior developer when working in a completely unfamiliar language.

**Disclaimer:**

* I had *no* prior experience with Rust.
* The project was largely generated with the help of AI tools such as Claude and GitHub Copilot.

---

## Day 1: Rapid MVP Setup (Nov 14)

Despite my complete lack of Rust knowledge, setting up a functional MVP happened surprisingly fast. In less than 24 hours, the foundations of a working FTP/SFTP client were in place:

* **CLI Structure**: Project initialization and argument handling.
* **Basic Protocols**: Simple file connection and transfer via FTP and SFTP.
* **Immediate Comfort**: Integration of `rustyline` for command history and auto-completion, and `owo-colors` for colored terminal output.

AI played a key role here: generating structures, modules, command examples, but also quick debugging of Rust concepts I didn't understand (like the *borrow checker*).

---

## Days 2-4: Feature Explosion (Nov 16-17)

Once the MVP was operational, the pace accelerated dramatically. Within two days, the tool went from a simple client to a feature-rich application.

### Productivity and Power

* **Background Transfers**: Complex implementation allowing downloads to be launched (`get file &`) while continuing to navigate.
* **Batch Operations**: Addition of `mget` and `mput` commands with wildcard support and recursion (`-r`).
* **Task Management**: `jobs` and `cancel` commands to manage long transfers.

### User Experience (UX)

* **Bookmarks**: System for saving favorite connections.
* **Enhanced Listings**: Sortable tabular display with icons and colors.
* **Smart Auto-completion**: Contextual suggestions for local and remote paths.

### Robustness and Security

* **Resilience**: Addition of automatic reconnection and retry mechanisms.
* **Security**: Integration of the `zeroize` crate for secure password cleanup in memory.

These additions were made smoothly thanks to AI's ability to quickly propose idiomatic Rust code for isolated features.

---

## Days 5-7: Stabilization and Refactoring (Nov 18-20)

After the euphoria of adding features, the final days were dedicated to consolidation. This is where the dynamic changed.

### The Need for Rigor

On November 18, the focus shifted to code quality:

* **Concurrency Safety**: Creation of `mutex_utils` to eliminate dangerous `unwrap()` calls on locks.
* **Unit Tests**: Writing a test suite for critical modules (`common`, `listing`, `transfer_manager`).

### AI's Limitation: Refactoring

On November 19, a complete refactoring plan was established (`REFACTORING_PLAN.md`). This is where the limits of AI assistance became most apparent:

* AI refactoring proposals often fell into **overengineering**.
* Some advice led to unnecessary abstractions or patterns too complex for this type of project.
* AI's lack of contextual understanding over time made it difficult to obtain *consistent* code from end to end.

As a senior developer, it was ultimately my own expertise that allowed me to structure the refactoring plan, simplify the architecture, and prioritize stability (tests, error handling) over complexity.

---

## Conclusion

This one-week experience shows that AI is a tremendous accelerator for:

* **Starting**: Going from zero to MVP in a few hours.
* **Exploring**: Discovering an unfamiliar language and its libraries (`crates`).
* **Producing**: Adding isolated features at a sustained pace.

However, when it comes to **refactoring**, **global consistency**, or long-term architecture, human expertise remains indispensable. AI allows you to move fast, but it's the developer who ensures you're heading in the right direction.
