# Clickjacking

## Authors
Gustav Rydstedt
Contributor(s): kingthorin, Andrew Smith, Prasun Srivastav

## Description
Clickjacking, also known as a "UI redress attack", occurs when an attacker uses transparent or opaque layers (typically `<iframe>` elements) to trick a user into clicking on a button or link on another page when they intended to click on the top-level page.

The attack essentially "hijacks" the clicks meant for the visible page and routes them to a hidden page beneath it, often without the user's knowledge.

## Mechanism
1. The attacker creates a malicious page.
2. The attacker embeds the target site in an `<iframe>` with the `opacity` set to `0` (making it invisible).
3. The attacker places a fake, attractive button or link over the invisible target action (e.g., "Win a Prize" over a "Delete Account" button).
4. The user clicks on the fake button, but effectively triggers the hidden action on the target site.

## Risks and Challenges
* This attack can be used to perform unauthorized actions on behalf of the user, such as changing passwords, transferring funds, or updating personal settings.
* It is effective against sites that do not employ modern anti-clickjacking protections.

## Remediation and Mitigation
There are two primary ways to defend against Clickjacking:

### 1. X-Frame-Options Header
The `X-Frame-Options` HTTP response header is a common defense. It tells the browser whether or not the site is allowed to be rendered in an `<iframe>`.
* `DENY`: The page cannot be displayed in a frame.
* `SAMEORIGIN`: The page can only be displayed in a frame on the same origin as the page itself.

### 2. Content Security Policy (CSP)
The `frame-ancestors` directive in CSP is the modern, more flexible approach to preventing Clickjacking.
* `frame-ancestors 'none'`: Similar to `DENY`.
* `frame-ancestors 'self'`: Similar to `SAMEORIGIN`.
* `frame-ancestors https://trusted.example.com`: Allows embedding only from specific domains.

## Conclusion
Modern web applications should prioritize `Content-Security-Policy: frame-ancestors` as the primary defense, while using `X-Frame-Options` for legacy browser compatibility.
