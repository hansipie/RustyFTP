#!/usr/bin/env python3
"""
Script to replace .lock().unwrap() with safe_lock() calls in transfer_manager.rs
"""

import re

def replace_lock_unwrap(content):
    """Replace .lock().unwrap() patterns with safe_lock()"""

    # Pattern 1: self.field.lock().unwrap()
    # Replace with safe_lock(&self.field, "context")
    patterns = [
        # active_transfers patterns
        (r'self\.active_transfers\.lock\(\)\.unwrap\(\)',
         'safe_lock(&self.active_transfers, "TransferManager::active_transfers")'),

        # completed_transfers patterns
        (r'self\.completed_transfers\.lock\(\)\.unwrap\(\)',
         'safe_lock(&self.completed_transfers, "TransferManager::completed_transfers")'),

        # active_batch_transfers patterns
        (r'self\.active_batch_transfers\.lock\(\)\.unwrap\(\)',
         'safe_lock(&self.active_batch_transfers, "TransferManager::active_batch_transfers")'),

        # completed_batch_transfers patterns
        (r'self\.completed_batch_transfers\.lock\(\)\.unwrap\(\)',
         'safe_lock(&self.completed_batch_transfers, "TransferManager::completed_batch_transfers")'),

        # task.lock().unwrap() patterns in closures
        (r't\.lock\(\)\.unwrap\(\)\.id',
         'safe_lock(&t, "transfer_task").id'),
    ]

    for pattern, replacement in patterns:
        content = re.sub(pattern, replacement, content)

    return content

def main():
    file_path = "src/transfer_manager.rs"

    with open(file_path, 'r', encoding='utf-8') as f:
        content = f.read()

    # Replace patterns
    new_content = replace_lock_unwrap(content)

    with open(file_path, 'w', encoding='utf-8') as f:
        f.write(new_content)

    print("[OK] Replacements completed in transfer_manager.rs")

if __name__ == "__main__":
    main()
