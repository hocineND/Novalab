# Novalab Connect — Experimental local browser companion

Status: proposed / deferred. Documentation only.

## Priority and scope

Finish the native 3D viewer roadmap (docs/native-3d-viewer-1.4.md), fix active desktop regressions, and validate the existing workflows before starting Connect. Complete R1–R6 under the existing development strategy; this future feature does not authorize starting R2 or changing the current milestone. No Connect implementation, dependency, migration, or release in this documentation commit.

Connect is an optional browser companion to the Windows desktop application, initially an explicitly experimental demonstration. It is not a replacement for the desktop application, a cloud service, or a second database. French responsive UI for iPhone/Safari, tablets and desktop browsers.

## E1 — Isolated demonstration

- Add a dedicated “Novalab Connect — Expérimental” settings section only when development is authorized.
- Disabled by default; enabling is explicit, stopping is immediate. The server stops on application exit, logout or disabling. No unattended startup.
- Start with loopback preview. Explicitly enable LAN access for a selected private network interface, with the current address and port displayed. Avoid automatic port forwarding, UPnP, public exposure or silent firewall changes. Handle address changes and occupied ports visibly.
- Display a genuine, scannable QR code encoding the current reachable local URL, generated locally. Also show the URL with a copy action. Refresh both when the address changes; remove them when stopped. Never put passwords, durable secrets, patient references or personal data into the QR code. An address QR code is not authentication.
- Scanning with a phone camera on the same permitted local network opens the browser. No internet dependency or app installation.
- Demo dashboard: Commandes, En production, Prêtes, Livraisons; sample work references and progress; responsive navigation Accueil, Travaux, Agenda, Compte. Clearly label all data as fictitious. No database access, real patient data, real account login, uploaded files or state-changing endpoint in E1.
- Serve static local assets; no CDN, analytics or third-party network calls. Bound requests, connections and timeouts. Avoid logging sensitive URL parameters. Report start/stop errors without affecting desktop functionality.

## Later milestones (not authorized yet)

| Phase | Deliverable |
| --- | --- |
| E1 | Local browser demonstration, opt-in server lifecycle and real QR code |
| E2 | Threat model, encrypted transport with verified trust, explicit device pairing, authentication, short-lived revocable sessions and role authorization |
| E3 | Authorized read-only real orders and production status; minimize data returned and reuse existing application services |
| E4 | Read-only agenda and deliveries |
| E5 | Authorized production updates, validation, audit, concurrency and conflict handling |
| E6 | Authorized mobile photo upload with file validation, size limits and existing managed storage |

A private Wi-Fi network is not a security boundary. Do not expose real records or credentials over plaintext HTTP. Before E3, validate encrypted transport and trust on actual iPhone/Windows browsers, authentication, session revocation, per-request role/case authorization, CSRF/origin protection for mutations, and privacy/data minimization. If safe transport is not available, retain fictitious-data mode. No cloud synchronization or remote internet access in this roadmap.

## Architecture and acceptance

Keep Connect isolated from the existing desktop UI and storage. Use a minimal embedded server with a reviewed dependency choice only if needed; reuse business rules and the authoritative SQLite database through permission-checked services in later phases, never direct browser database access. Do not add a parallel business engine. Do not change working prescription defaults, prices, buttons, workflows or viewer behavior for the sake of Connect.

E1 acceptance: off means no listener; on serves only demo data; QR opens the correct address from a phone on the permitted LAN; stop closes the listener; network errors do not affect desktop operation; no real records are reachable; no external connections are required. Test Windows firewall behavior, Safari, Chrome/Edge, changing Wi-Fi IP, logout and shutdown. Test and compile once per related batch, update PROGRESS.md, and commit only to dev. No release without approval.
