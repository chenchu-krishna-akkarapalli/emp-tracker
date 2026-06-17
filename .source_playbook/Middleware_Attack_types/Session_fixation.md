# Session Fixation

## Description
Session fixation is an attack that permits an attacker to hijack a valid user session [cite: 1]. The attack exploits the way an application manages the session identifier (SID) [cite: 1].

## How it Works
1. **Fixing the Session:** The attacker obtains a valid session identifier (SID) from the target application (e.g., by visiting the application themselves) [cite: 1].
2. **Enticement:** The attacker lures the victim into using that specific session identifier [cite: 1]. This can be done by sending the victim a link that includes the SID (e.g., `http://example.com/?SID=12345`) [cite: 1].
3. **Authentication:** The victim clicks the link and logs into the application using that pre-defined session identifier [cite: 1].
4. **Hijacking:** Because the application kept the same SID before and after the login process, the attacker can now use the same SID (12345) to access the victim's session [cite: 1].

## Impact
Successful session fixation allows an attacker to [cite: 1]:
* Gain unauthorized access to the victim's account [cite: 1].
* Perform actions on behalf of the victim [cite: 1].

## Prevention and Mitigation
* **Regenerate Session ID:** The most effective defense is to regenerate the session identifier immediately after a successful login [cite: 1]. This invalidates the old SID, making it useless to the attacker [cite: 1].
* **Do Not Accept External SIDs:** Configure the application to ignore session identifiers provided in URLs (e.g., via GET/POST parameters) [cite: 1].
* **Secure Session Management:** Ensure session IDs are random and sufficiently long to be unpredictable [cite: 1].

## References
- [OWASP Session Fixation Attack](https://owasp.org/www-community/attacks/Session_fixation)
