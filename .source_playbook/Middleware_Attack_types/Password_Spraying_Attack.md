# Password Spraying Attack

## Description
Password spraying is a type of brute-force attack where an attacker attempts to gain unauthorized access to multiple accounts by using a single, commonly used password against a large list of usernames. 

Unlike traditional brute-force attacks that attempt many passwords against a single account, password spraying targets many accounts with few passwords.

## How the Attack Works
1. **Username Collection:** The attacker gathers a list of valid usernames for the target application.
2. **Low-Frequency Attempts:** The attacker attempts the same password (e.g., `Summer2026!`, `Welcome123`) against the entire list of usernames.
3. **Evasion:** Because the attacker only attempts a single password against each account, the frequency of failed login attempts for any specific account remains low. This is a strategic move to **avoid triggering account lockout policies** that are typically designed to detect and block multiple failed attempts against one account.

[Image of a password spraying attack flow: one password tested against multiple accounts to evade lockouts]

## Why it is Dangerous
- **Evasion of Security Controls:** It effectively bypasses standard account lockout mechanisms.
- **High Success Rate:** In organizations where default passwords are used or users choose common, predictable passwords, this technique is highly successful.

## Prevention and Mitigation
- **Account Lockout Policies:** Implement lockout policies that track both username and password fields.
- **Multi-Factor Authentication (MFA):** Require MFA for all accounts, especially those accessible from external networks.
- **Password Policies:** Enforce strong password complexity requirements to prevent the use of common or easily guessable passwords.
- **Force Password Changes:** Require users to change their password immediately upon their first login if a default password was assigned.
- **CAPTCHA:** Use CAPTCHA to verify that the request is coming from a human, particularly after a few failed attempts.

## References
- [OWASP Password Spraying Attack](https://owasp.org/www-community/attacks/Password_Spraying_Attack)
- [MITRE ATT&CK: Password Spraying (T1110.003)](https://attack.mitre.org/techniques/T1110/003/)
