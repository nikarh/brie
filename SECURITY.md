# Security

brie runs what its configuration file says, with the permissions of the user who runs it; the configuration is
trusted. Security issues are ways for anything else to make brie or briectl run, write or leak something: an archive
or a response from a download source, SteamGridDB or GitHub that writes files outside the directories brie puts them
in, or runs code that the configuration didn't ask for; the GitHub token or the SteamGridDB API key sent anywhere but
to their own services; TLS connections that accept a certificate they shouldn't.

Please report them privately, through
[GitHub's vulnerability reporting](https://github.com/nikarh/brie/security/advisories/new), not in a public issue.
