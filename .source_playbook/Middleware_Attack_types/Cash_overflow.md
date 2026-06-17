# Cash Overflow

## Author
psiinon
Contributor(s): Andrew Smith, kingthorin

## Description
A Cash Overflow attack is a Denial of Service (DoS) attack specifically aimed at exceeding the hosting costs for a cloud application. The goal is to either bankrupt the service owner or push the application beyond its cost limits, causing the cloud service provider to automatically disable the application.

## Risk Factors
* **Ease of Attack:** Fairly easy to launch if the attacker has access to sufficient resources.
* **Detection:** Quickly detected due to immediate service downtime, excessive resource consumption, and logging.
* **Impact:** Usually limited to the loss of availability for the application.

## Related Controls
* [DoS Prevention Techniques](https://owasp.org/www-community/attacks/Denial_of_Service)

## References
* [Denial of Service through Resource Depletion](https://owasp.org/www-community/attacks/Denial_of_Service)
