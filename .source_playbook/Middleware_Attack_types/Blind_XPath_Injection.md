# Blind XPath Injection

## Description
XPath is a type of query language that describes how to locate specific elements (including attributes, processing instructions, etc.) in an XML document. Since it is a query language, XPath is somewhat similar to Structured Query Language (SQL), however, XPath is different in that it can be used to reference almost any part of an XML document without access control restrictions. In SQL, a “user” (which is a term undefined in the XPath/XML context) may be restricted to certain databases, tables, columns, or queries. Using an XPATH Injection attack, an attacker is able to modify the XPATH query to perform an action of their choosing.

Blind XPath Injection attacks can be used to extract data from an application that embeds user supplied data in an unsafe way. When input is not properly sanitized, an attacker can supply valid XPath code that is executed. This type of attack is used in situations where the attacker has no knowledge about the structure of the XML document, or perhaps error messages are suppressed, and is only able to pull one piece of information at a time by asking true/false questions (booleanized queries), much like Blind SQL Injection. 

For more information, please see the article on regular XPATH Injection.

## Risk Factors
TBD

## Examples
*(No specific examples provided on the dedicated Blind XPath Injection page, but techniques typically rely on injecting Boolean logic expressions into queries to deduce XML content structure and values bit by bit based on the page's response changes).*

## Related Threat Agents
* (See regular XPATH Injection threat agents)

## Related Attacks
* XPATH Injection
* Blind SQL Injection

## Related Controls
* Parameterized XPath queries
* Precompiled XPath queries
* Strict input validation and sanitization
