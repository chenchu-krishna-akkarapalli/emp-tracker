# Open Redirect

## Description
Open Redirect (also known as Unvalidated Redirects and Forwards) is a security vulnerability that occurs when a web application redirects users to a URL supplied via an unvalidated parameter. Because the redirect target is controlled by the user, an attacker can substitute a malicious URL, tricking the user into visiting an attacker-controlled site.

## How it Works
Applications often use redirects for legitimate workflows (e.g., redirecting back to a requested page after login, or after completing an action). An open redirect occurs when the destination URL is taken from user input without verification.

[Image of an Open Redirect attack flow: Attacker crafts a link using a trusted domain that redirects the victim to a malicious site]

### Example
A vulnerable application might have a URL like this:
`https://example.com/login?next=https://example.com/profile`

An attacker can modify the `next` parameter:
`https://example.com/login?next=https://evil.com/fake-login`

Because the victim sees the link starting with `example.com` (a trusted domain), they trust it. After logging in, the application redirects them to the attacker's site, which might mimic the real login page to harvest credentials.

## Why it is Dangerous
* **Phishing:** It adds credibility to phishing attacks by leveraging the reputation of a trusted domain.
* **Exploit Chains:** It serves as a building block for more complex attacks, such as stealing OAuth tokens or bypassing SSRF protections.
* **Trust Erosion:** It damages the trust users have in the legitimate business.

## Prevention
1. **Avoid User Input:** Simply avoid using redirects that rely on user-controllable input.
2. **Use Indirect References:** Map short names, IDs, or tokens on the server side to a full, predefined target URL.
3. **Allow-listing:** Use an allow-list of permitted domains or paths. Never rely on block-lists or complex string matching (e.g., `startsWith`).
4. **Validation:** Always use built-in URL parsing functions rather than parsing URLs with string operations or regex.
5. **Interstitial Warning:** If you must redirect to an external site, display a warning page informing the user that they are leaving your site.

## References
- [OWASP Open Redirect Page](https://owasp.org/www-community/attacks/open_redirect)
- [OWASP Unvalidated Redirects and Forwards Cheat Sheet](https://cheatsheetseries.owasp.org/cheatsheets/Unvalidated_Redirects_and_Forwards_Cheat_Sheet.html)
