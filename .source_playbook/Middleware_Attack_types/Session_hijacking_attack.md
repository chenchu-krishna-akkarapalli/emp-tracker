# Session Hijacking Attack

## Description
Session hijacking is an attack where a user's session is taken over by an attacker [cite: 9]. This occurs when an attacker obtains the session identifier (often a session cookie) and uses it to impersonate the legitimate user, gaining unauthorized access to their session and data [cite: 9].

## How it Works
The security of many web applications relies on the session identifier to maintain the state of the user after they have authenticated [cite: 9]. If an attacker steals this identifier, they can bypass the authentication process entirely [cite: 9].

### Common Methods
* **Session Sniffing:** An attacker intercepts the session identifier over an unencrypted network connection (e.g., HTTP) [cite: 9].
* **Cross-Site Scripting (XSS):** An attacker injects malicious scripts into a web page, which are then executed in the victim's browser, allowing the attacker to steal the session cookie [cite: 9].
* **Session Prediction:** An attacker predicts or guesses the session ID if the application uses weak or predictable session generation algorithms [cite: 9].
* **Man-in-the-Middle (MitM) Attacks:** An attacker positions themselves between the user and the server to intercept traffic [cite: 9].

## Impact
Successful session hijacking allows an attacker to [cite: 9]:
* Access the victim's account and private information [cite: 9].
* Perform actions on behalf of the user [cite: 9].
* Potentially escalate privileges if the victim is an administrator [cite: 9].

## Prevention and Mitigation
* **Use Transport Layer Security (TLS):** Always encrypt traffic using HTTPS to prevent session ID interception [cite: 9].
* **Secure Cookie Attributes:** Use `HttpOnly` (prevents client-side script access), `Secure` (ensures cookies are sent only over HTTPS), and `SameSite` (helps mitigate CSRF/hijacking risks) flags [cite: 9].
* **Session ID Regeneration:** Regenerate the session ID after a successful login to invalidate any previous (potentially compromised) identifiers [cite: 9].
* **Timeouts:** Implement idle and absolute session timeouts to limit the window of opportunity for an attacker [cite: 9].
* **Strict Session Management:** Use strong, random session IDs that are difficult to guess [cite: 9].

## References
- [OWASP Session Hijacking Attack](https://owasp.org/www-community/attacks/Session_hijacking_attack)
