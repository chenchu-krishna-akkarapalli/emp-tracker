# Server-Side Request Forgery (SSRF)

## Overview
Server-Side Request Forgery (SSRF) is a vulnerability where an attacker abuses a server's functionality to make it send requests to unintended locations. By manipulating the URLs that the server accesses, an attacker can read or update internal resources that are otherwise protected from public access.

## How it Works
1. **Targeting Functionality:** The application has a feature that fetches data from a URL (e.g., image upload from URL, webhooks, or import functionality).
2. **Manipulation:** The attacker provides a malicious URL instead of the intended one. 
3. **Execution:** The server, acting as a trusted entity, performs the request to the attacker's chosen destination.

[Image of an SSRF attack flow: Attacker sends malicious request -> Web Server -> Internal/Private resource]

## Potential Targets
Because the server performs these requests internally, it can often access resources not exposed to the internet:
* **Cloud Metadata Services:** Accessing endpoints like `http://169.254.169.254/` (common in AWS/GCP/Azure) to retrieve configuration data, credentials, or API keys.
* **Internal Services:** Interacting with internal databases, management interfaces, or REST APIs that lack external authentication.
* **Local Files:** Accessing local files using the `file://` protocol.

## Why it is Dangerous
* **Bypasses Security:** It circumvents network-level security, such as firewalls and access control lists (ACLs), because the request originates from a trusted internal server.
* **Information Disclosure:** Allows attackers to map internal networks and exfiltrate sensitive configuration data.

## Prevention
* **Input Validation:** Use a strict allow-list of permitted domains, protocols, and ports. Never trust user-supplied URLs.
* **Network Segregation:** Restrict the server's ability to access internal network resources via firewall rules.
* **Disable Unnecessary Protocols:** Restrict the server's request library to only use necessary protocols (e.g., `http` and `https` only; disable `file://`, `gopher://`, etc.).
* **Authentication:** Ensure all internal services require proper authentication, even if they are only accessible from within the internal network.

## References
- [OWASP Server-Side Request Forgery Prevention Cheat Sheet](https://cheatsheetseries.owasp.org/cheatsheets/Server_Side_Request_Forgery_Prevention_Cheat_Sheet.html)
- [OWASP SSRF Page](https://owasp.org/www-community/attacks/Server_Side_Request_Forgery)
