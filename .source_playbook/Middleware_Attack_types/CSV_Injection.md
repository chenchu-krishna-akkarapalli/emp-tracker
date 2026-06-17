# CSV Injection (Formula Injection)

## Authors
Timo Goosen, Albinowax
Contributor(s): kingthorin, Prasun Srivastav

## Description
CSV Injection, also known as Formula Injection, occurs when websites embed untrusted input inside CSV files. When a spreadsheet program such as Microsoft Excel or LibreOffice Calc is used to open a CSV, any cells starting with `=` will be interpreted by the software as a formula.

Maliciously crafted formulas can be used for three key attacks:
1. **System Hijacking:** Exploiting vulnerabilities in the spreadsheet software (e.g., CVE-2014-3524).
2. **User Social Engineering:** Exploiting the user's tendency to ignore security warnings in spreadsheets that they downloaded from their own website.
3. **Data Exfiltration:** Exfiltrating contents from the spreadsheet, or other open spreadsheets.

## Risks and Challenges
This attack is difficult to mitigate. It is important to note that Microsoft Excel may remove quotes or escape characters from CSV cells when a file is saved and re-opened. Consequently, commonly suggested mitigations may fail, and previously escaped formulas may become active again.

## Remediation and Mitigation
It is insufficient to only ensure that untrusted user input does not start with `=`, `+`, `-`, `@`, `Tab` (0x09), `Carriage return` (0x0D), or `Line feed` (0x0A). You must also account for field separators (e.g., `,`, `;`) and quotes (e.g., `"`, `'`), as attackers could use these to start a new cell and inject dangerous characters.

### Standard Sanitization Techniques
Apply the following sanitization to each field:
* Wrap each cell field in double quotes.
* Prepend each cell field with a single quote.
* Escape every double quote using an additional double quote.

*Note: These techniques are not reliable in Microsoft Excel after saving and re-opening the file.*

### Excel-Resistant Mitigation
To reliably prevent formula execution in Microsoft Excel, prefix any cell starting with `=`, `+`, `-`, or `@` with a tab character (`0x09`) inside the quoted field.

| Input | Escaped Output |
| :--- | :--- |
| `=1+2` | `"	=1+2"` |

**Trade-off:** The tab character remains part of the data and may affect downstream processing. This mitigation is best suited for files intended for human viewing in spreadsheet applications.

## Conclusion
There is no universal CSV sanitization strategy safe for all spreadsheet applications and all downstream consumers.
