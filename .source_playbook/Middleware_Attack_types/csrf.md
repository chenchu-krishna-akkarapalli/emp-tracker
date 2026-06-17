# Cross-Site Request Forgery (CSRF)

## Overview
Cross-Site Request Forgery (CSRF) is a web security vulnerability that allows an attacker to induce users to perform actions they do not intend to perform. It exploits the trust a website has in a user's browser, specifically regarding how browsers automatically include session cookies with requests.

## How it Works
A CSRF attack typically requires three key conditions:
1. **Relevant Action:** There is an action within the application that the attacker wants to induce (e.g., changing a password, transferring funds).
2. **Cookie-based Session Handling:** The application relies solely on session cookies to identify the user.
3. **No Unpredictable Request Parameters:** The application does not require any parameters that are unpredictable (like a secret token) to complete the request.

### The Attack Flow
[Image of the CSRF attack flow: Victim logs into site, attacker lures victim to malicious site, malicious site triggers forged request to target site with victim's cookies]

1. **Authentication:** The user logs into a vulnerable web application, and the browser stores a session cookie.
2. **Enticement:** The attacker uses social engineering (e.g., a malicious link in an email) to trick the user into visiting a site controlled by the attacker.
3. **Forged Request:** The attacker's site triggers a request to the vulnerable application. Because the victim is already authenticated, the browser automatically attaches the session cookies, making the request appear legitimate to the target server.

## Impact
A successful CSRF attack can lead to:
- Unauthorized state-changing actions (e.g., funds transfer, password changes).
- Compromise of account data.
- Full account takeover (especially if the victim is an administrator).

## Prevention
- **Anti-CSRF Tokens:** The most common defense is using a unique, unpredictable token (Synchronizer Token Pattern) embedded in state-changing forms.
- **SameSite Cookie Attribute:** Setting cookies to `SameSite=Strict` or `Lax` to restrict cross-site cookie transmission.
- **Custom Request Headers:** Using headers that browsers restrict from cross-origin requests (e.g., `X-Requested-With`).
- **Verify Origin/Referer Headers:** Checking the source of the request to ensure it originated from the trusted site.
- **Avoid GET for State Changes:** Never use `GET` requests to perform sensitive actions; use `POST`, `PUT`, or `DELETE`.

## References
- [OWASP CSRF Prevention Cheat Sheet](https://cheatsheetseries.owasp.org/cheatsheets/Cross_Site_Request_Forgery_Prevention_Cheat_Sheet.html)
- [OWASP Web Security Testing Guide: Testing for CSRF](https://owasp.org/www-project-web-security-testing-guide/latest/4-Web_Application_Security_Testing/06-Session_Management_Testing/05-Testing_for_Cross_Site_Request_Forgery)
