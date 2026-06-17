# Custom Special Character Injection Overview

## Description
Custom Special Character Injection occurs when an application fails to properly filter or quote special characters or reserved words specific to a custom or proprietary language/representation used by that product. This vulnerability allows attackers to modify the syntax, content, or commands before they are processed by the end system.

## How It Works
The vulnerability lies in the application's reliance on custom parsing logic that does not sufficiently distinguish between data and control characters. Attackers inject specific character sequences that the application's backend or proprietary parser interprets as control signals rather than literal data.

## Examples

### Example 1: Terminal/Command Input
An application might pass user input directly to a system terminal without sanitization. If the application lacks robust signal handling, an attacker can input control character combinations (e.g., `Ctrl+C` or `Ctrl+Z`) to interrupt or suspend program execution (e.g., sending `SIGINT` or `SIGSTOP` signals).

### Example 2: Modem Disconnect Sequence
In older telecommunications systems (e.g., modems), the sequence `+++ATH0` was a proprietary "escape" command used to command a modem to hang up. If a system allowed user input to be processed by a modem without filtering this specific string, an attacker could trigger a disconnection simply by sending the sequence through a communication channel (like an IRC channel) where the modem would interpret it as a command.

## Prevention
* **Input Validation**: Strictly validate all user-supplied input against an allow-list of permitted characters.
* **Proper Quoting/Escaping**: Ensure that all special characters used by proprietary parsers are appropriately escaped or quoted before being processed.
* **Context-Aware Encoding**: Understand the requirements of the specific subsystem or language parsing the data and apply the correct defensive encoding.
