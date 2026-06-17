# Forced Browsing Overview

## Description
Forced browsing is an attack where an attacker attempts to access pages that are not linked or intended for public view [cite: 11]. It exploits the fact that web servers often contain resources (such as administrative pages, backup files, or configuration files) that are not protected by access control mechanisms [cite: 11].

## How It Works
1. **Discovery**: An attacker uses automated tools or manual techniques to guess or discover URLs that are not publicly visible [cite: 11].
2. **Brute Force/Dictionary Attacks**: Attackers may use lists of common filenames or directory names to identify hidden resources [cite: 11].
3. **Traversal**: Attackers traverse directories to identify files that might be left exposed by misconfiguration, such as `admin.php`, `config.php.bak`, or `test.html` [cite: 11].
4. **Access**: If the server allows access to these resources without authentication, the attacker can view sensitive information or perform unauthorized actions [cite: 11].

## Consequences
* **Information Disclosure**: Exposure of sensitive data, such as credentials or configuration details [cite: 11].
* **Privilege Escalation**: Unauthorized access to administrative or restricted functionality [cite: 11].
* **Surface Area Expansion**: Gaining deeper insight into the application's structure for further attacks [cite: 11].

## Prevention & Best Practices
* **Access Control**: Implement robust access control lists (ACLs) to ensure that only authorized users can access sensitive pages, regardless of whether they are linked [cite: 11].
* **Configuration Management**: Remove unnecessary files, backups, and documentation from the web server root [cite: 11].
* **Directory Indexing**: Disable directory listing/indexing on the web server to prevent attackers from viewing the contents of directories [cite: 11].
* **Monitoring**: Monitor server logs for suspicious activity, such as a high volume of 404 (Not Found) errors, which may indicate a forced browsing attempt [cite: 11].