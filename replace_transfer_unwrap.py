#!/usr/bin/env python3
"""Replace .lock().unwrap() in transfer files"""
import re

def replace_in_file(filepath):
    with open(filepath, 'r', encoding='utf-8') as f:
        content = f.read()

    # Add import if not present
    if 'use crate::mutex_utils::safe_lock;' not in content:
        # Find the first use statement and add after it
        content = re.sub(
            r'(use [^;]+;)',
            r'\1\nuse crate::mutex_utils::safe_lock;',
            content,
            count=1
        )

    # Replace common patterns
    replacements = [
        (r'task\.lock\(\)\.unwrap\(\)\.is_cancelled\(\)',
         'safe_lock(&task, "transfer::task").is_cancelled()'),

        (r'task_clone\.lock\(\)\.unwrap\(\)\.is_cancelled\(\)',
         'safe_lock(&task_clone, "transfer::task_clone").is_cancelled()'),

        (r'task_clone\.lock\(\)\.unwrap\(\)\.update_progress\(',
         'safe_lock(&task_clone, "transfer::task_clone").update_progress('),

        (r'task\.lock\(\)\.unwrap\(\)\.progress\.lock\(\)',
         'safe_lock(&task, "transfer::task").progress.lock()'),

        (r'task\.lock\(\)\.unwrap\(\)\.resume_from',
         'safe_lock(&task, "transfer::task").resume_from'),

        (r'let mut task_lock = task\.lock\(\)\.unwrap\(\);',
         'let mut task_lock = safe_lock(&task, "transfer::task");'),

        (r'let task_lock = task\.lock\(\)\.unwrap\(\);',
         'let task_lock = safe_lock(&task, "transfer::task");'),
    ]

    for pattern, replacement in replacements:
        content = re.sub(pattern, replacement, content)

    with open(filepath, 'w', encoding='utf-8') as f:
        f.write(content)

    print(f"[OK] Replaced patterns in {filepath}")

replace_in_file("src/ftp_transfer.rs")
replace_in_file("src/sftp_transfer.rs")
