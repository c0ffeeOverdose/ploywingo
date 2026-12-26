# Reporting a vulnerability

Contact the repository owner privately through a shared private channel.
If GitHub offers **Security → Report a vulnerability**, use that form.
If neither option is available, request a private contact in an issue
without posting details of the vulnerability.

Include the affected commit, reproduction steps and impact. Never send
login codes, QR codes, chat history or Wine profiles.

## Local compatibility certificate

Ploywingo generates a self-signed certificate and private key inside the
dedicated Wine profile. It signs copies of Wine DLLs in that profile so LINE's
system-library check can pass. The certificate resembles Microsoft's Windows
signer metadata because LINE checks for it, but it is not issued by Microsoft
and is not added to the system trust store. Only use this profile for LINE.
