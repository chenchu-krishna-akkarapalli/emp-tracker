# XSRF (Cross-Site Request Forgery)

## Overview
XSRF stands for Cross-Site Request Forgery and is synonymous with CSRF. The terms are often used interchangeably to describe the same class of web security vulnerability.

## What is XSRF/CSRF?
Cross-Site Request Forgery (CSRF or XSRF) is an attack that forces an authenticated user to execute unwanted actions on a web application in which they are currently authenticated. 

Because browsers automatically include credentials such as session cookies with requests to the target domain, the web application cannot distinguish between a legitimate request made by the user and a forged request initiated by an attacker.

## Mechanism
An XSRF attack relies on:
1. **User Authentication:** The victim has an active session (e.g., login cookie) with the target web application.
2. **Social Engineering/Luring:** The attacker tricks the victim into visiting a malicious website or clicking a link that triggers a hidden HTTP request to the vulnerable application.
3. **Execution:** The victim's browser sends the forged request along with the victim's session cookies, causing the action to be performed as the authenticated user.

[Image of a sequence diagram showing CSRF attack flow: User browser, Malicious site, Vulnerable web server]

## Prevention
Effective defenses against XSRF/CSRF include:
- **Anti-CSRF Tokens (Synchronizer Token Pattern):** Including a unique, secret, and unpredictable token in every state-changing request.
- **SameSite Cookie Attribute:** Setting cookies to `SameSite=Strict` or `SameSite=Lax` to prevent browsers from sending cookies with cross-site requests.
- **Double Submit Cookies:** Verifying that a cookie value matches a value in the request parameter.
- **Custom Request Headers:** Leveraging headers like `X-Requested-With`, which are restricted by browser cross-origin policies.
- **Re-authentication:** Requiring users to re-enter their password or perform multi-factor authentication for critical actions.

## References
- [OWASP CSRF Prevention Cheat Sheet](https://cheatsheetseries.owasp.org/cheatsheets/Cross_Site_Request_Forgery_Prevention_Cheat_Sheet.html)
