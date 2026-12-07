# Security policy

Portelo shows third-party web pages next to its own interface, so it treats every service page as untrusted. The *Security model* section of the [README](README.md#security-model) describes the barriers involved.

## Reporting a vulnerability

Please **do not open a public issue**. Report it privately through GitHub: the repository's *Security* tab → *Report a vulnerability*.

Include what you can of:

- what an attacker can do, and from where (a service page, a link, a crafted export file, the network…);
- the steps to reproduce it, with a minimal page or file if one is needed;
- the Portelo version (*Settings* shows it), how it was installed (AppImage, `.deb`, Flatpak, Snap, built from source) and the distribution and desktop.

You should get an answer within a week. Once the problem is confirmed, a fix is prepared privately and released, and the advisory is published with credit to you, unless you prefer otherwise.

## Supported versions

Only the latest release gets security fixes. AppImages update themselves; other packages are updated by their package manager.

## Scope

In scope, for example:

- a service page (or a popup it opens) invoking Portelo commands, or reading another service's cookies or storage;
- getting around the navigation, popup, download or permission rules;
- the icon downloader reaching addresses on your network;
- a certificate being trusted without the user accepting it on the error card;
- an update that is not signed by the project being installed;
- an imported configuration file storing values the interface would refuse, or keeping a trusted certificate, a device permission or a proxy the user did not choose to keep.

Out of scope:

- vulnerabilities in WebKitGTK itself: report them to [WebKit](https://webkit.org/security-policy/), and tell us if Portelo should work around them;
- problems in the web services you add to Portelo;
- attacks that need control of your user account or your files (such as editing `config.json`).
