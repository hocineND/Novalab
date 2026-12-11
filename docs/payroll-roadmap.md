# Novalab — Paie, fiscalité & charges sociales (Algeria)

**Status:** future design proposal; not implemented or legally certified.  
**Priority:** after the architectural refactoring (R1–R6). Do not start payroll during R1.  
**Target:** small Algerian dental laboratories; native Windows, Rust, Iced, SQLite, French UI, offline-first, lightweight. Release number to be decided later.

## 1. Product scope and navigation

Extend the existing Personnel workspace rather than create a separate ERP or duplicate employee identities.

| Section | Purpose |
| --- | --- |
| Employés | Existing employee identity, qualifications and production assignments |
| Contrats | Effective-dated employment terms and remuneration |
| Présences & congés | Work time, absences, overtime and leave |
| Paie | Monthly calculation, review, approval and payslips |
| Déclarations | CNAS and DGI reporting and export preparation |
| Coûts du personnel | Employer cost and productive-hour labour rates |

Maintain one personnel identity and employment history. Separate an employee's payroll permissions from access to production, even when the employee also has an application account.

## 2. Reference materials and statutory research

The owner supplied the following private working references, retained outside the public repository:

- Historical salary workbook and 2023 payslip examples: workflow, recurring components and presentation; not evidence of legally correct calculations.
- DGI IRG 2022 table and user manual: historical reference values and documented calculator use.
- Supplied Java source (`irg_f.java`, titled IRG 2020 in its GUI) and executable: reference implementation to compare against legislation and official tables. The source is Java, not JavaScript; do not assume the source and executable are identical or their results correct.
- Annual individual income declaration G1 spreadsheet: distinguish it from employer payroll declarations.
- Online 2026 Algerian payslip workbook: configurable fiscal parameters, absences, overtime, bonuses, employee/employer contributions and total employer cost. Its formulas and legal assumptions require independent review.

Use official DGI, CNAS and Journal officiel publications as authoritative references. Record publication, legal article, effective period, scope and verification date for each rule. Verify the legal status and reuse rights of all reference materials before extracting or redistributing data. No dependency on Java, Excel, or the supplied executable; do not execute or bundle the executable.

**Research candidates, not approved defaults:**

| Item | Working reference to verify |
| --- | --- |
| SNMG | 24,000 DA from January 2026; verify decree and applicability |
| Standard working time | 40 hours/week; 173.33 monthly reference hours where applicable |
| Overtime | Minimum premium of 50% where applicable |
| General social contributions | 9% employee, 25% employer, 0.5% social works; verify bases, exceptions, minimums and allocation |
| Monthly IRG exemption | Taxable income up to 30,000 DA under the relevant rules |
| First IRG abatement | 40%, subject to statutory monthly limits |
| Additional abatements | General and eligible special categories; verify income thresholds, formulas and rounding |
| Non-monthly remuneration | Verify the separate applicable withholding regime |
| Allowances | Verify separate CNAS and IRG treatment for meals, transport, reimbursements and other benefits |

Do not silently apply 2022 rules to 2026 or later. Resolve discrepancies between historical payslips, spreadsheet formulas and official tables. Verify contribution floors, caps if applicable, exemptions, remuneration classification, employment categories, declarations and rounding. Record unresolved questions as blockers. Unverified rule versions must not be used to approve live payroll.

## 3. Monthly workflow

1. **Ouvrir la période:** retrieve employees with active contracts for the selected period; carry forward recurring components and effective terms.
2. **Saisir les variables:** record hours, absences, leave, overtime, exceptional bonuses and deductions. Do not copy one-off variables automatically into the next month.
3. **Calculer:** deterministic preview of gross salary, contribution bases, deductions, tax, net due and employer costs, with rule version.
4. **Contrôler:** identify incomplete inputs, invalid contracts, inconsistent bases and unusual changes compared with the preceding period; show explainable calculation details.
5. **Valider et clôturer:** authorized explicit approval; freeze inputs, applied rule version, results and audit record.
6. **Payer et déclarer:** create individual payslips, track payments and prepare statutory reporting. Approval, payment and filing are distinct statuses.

Allow authorized corrections through linked correction records; do not overwrite validated historical payroll. Prevent duplicate payroll runs for the same employee and period. Provide explicit review of retroactive contract or rule changes.

## 4. Native interface proposal

Reuse existing theme, form controls, cards, PDF viewer, printing, notifications, accessibility and responsive conventions. One workspace under Personnel, not additional permanent main-navigation entries.

- Period selector with overview: active employees, calculations ready, missing information, validated payroll, amounts due and paid.
- Employee list with search and status, selected employee's salary inputs and calculation detail.
- Recurring remuneration from contracts, editable monthly variables, and visible bases and breakdowns.
- Calculation trace: gross, CNAS base, employee contributions, taxable income, IRG, other deductions, net due, employer contributions and total employer cost.
- Clear simulation vs validated status; preview payslip before approval, explicit save/confirm, clear warnings and correction workflow.
- On narrow windows, stack sections; use contextual toolbars and scrollbars only where needed.
- Protect compensation totals and salary details from unauthorized users.

Illustrative synthetic payroll example (not a legal calculation or acceptance fixture):

| Input or result | DA |
| --- | ---: |
| Base salary | 60,000.00 |
| Performance bonus | 5,000.00 |
| Meal allowance | 3,000.00 |
| Transport allowance | 2,000.00 |
| Gross | 70,000.00 |
| Assumed social base | 65,000.00 |
| Employee contribution at 9% | 5,850.00 |
| Assumed taxable income | 64,150.00 |
| Employer contributions at assumed 25% + 0.5% | 16,575.00 |
| Illustrative employer cost before other obligations | 86,575.00 |

The example assumes the allowances are excluded from the social base but included in taxable pay; that assumption is not legally established. IRG and net pay must be calculated using verified rules, not copied from an unverified spreadsheet or prototype.

## 5. Salary rubric catalogue

Define stable internal codes and structured classifications rather than hardcoding one payslip layout.

| Proposed code | Rubrique | Calculation basis |
| --- | --- | --- |
| R100 | Salaire de base | Monthly or hourly |
| R110 | Absences | Days or hours |
| R120 | Heures supplémentaires | Hours and applicable premium |
| R130 | Prime de rendement | Fixed or percentage |
| R140 | Prime d'ancienneté | Applicable rule |
| R200 | CNAS salarié | Statutory contribution |
| R300 | Panier | Daily/monthly |
| R310 | Transport | Daily/monthly |
| R400 | IRG | Statutory tax |
| R500 | Prime exceptionnelle | Applicable non-monthly treatment |
| R600 | Allocations familiales | Eligibility and payment responsibility |
| R700 | Acompte sur salaire | Payment reconciliation |

Each rubric has an effective-dated identity, description, earning/deduction/reimbursement type, recurring or exceptional frequency, calculation method, CNAS treatment, IRG treatment, statutory source and validation state. Classification depends on legal substance, not the label. Distinguish employer-paid amounts from benefits merely administered on behalf of another body. Limit customization to valid, reviewed combinations; never permit silent overrides of statutory rules.

## 6. Production costing integration

Reuse the existing personnel/resource costing, production plans, actual usage and historical rate records.

- Calculate total employer cost using the validated payroll plus any applicable employer obligations. Distinguish payroll expense, employee withholding liabilities and employer charges.
- Derive a reviewed labour rate from employer cost and eligible productive hours, not simply paid contractual hours. Account for leave, training, downtime and administrative activities; define a consistent allocation period and method.
- Keep planned and actual labour rates separate. Approve an effective-dated rate snapshot before using it in production estimates or actual cost records.
- Allocate labour to recorded production time. Do not expose individual salary details to production users.
- Avoid double counting payroll expenses and allocated production costs in financial reporting.
- Historical recorded costs must remain unchanged after salary increases or payroll corrections; use explicit adjustments when necessary.

Illustration: 86,575 DA monthly employer cost / 120 productive hours = approximately 721.46 DA/hour; 90 minutes of production = 1,082.19 DA. These are synthetic inputs, not verified legal payroll outputs.

## 7. Documents and declarations

| Output | Proposed support |
| --- | --- |
| Bulletin de paie | Individual monthly PDF |
| Livre de paie | Consolidated payroll register |
| État des salaires | Monthly employee summary |
| G50 | Applicable IRG withholding reporting data |
| G29 | Employer annual salary declaration |
| DAC | CNAS contribution declaration |
| DAS | Annual CNAS salary declaration |
| Attestation de salaire | Employee certificate |
| État des paiements | Salary payment reconciliation |

Verify official forms, mandatory fields, submission deadlines, filing frequencies, employer eligibility, electronic formats and retention requirements before implementation. G1 is an individual income declaration, not a substitute for an employer declaration.

Initial scope: native printable PDFs and reviewed exports; no automatic government-portal submission. Track preparation/export and user-confirmed filing separately. Reconcile totals with approved payroll and contribution liabilities.

## 8. Technical architecture

```text
Existing Personnel + effective-dated contracts + time/attendance
                         |
     Versioned fiscal and social rules + salary rubrics
                         |
            Pure deterministic Rust payroll engine
                         |
        SQLite approved payroll snapshots + audit trail
                         |
       PDF documents / declaration exports / labour rates
                         |
          Existing production costing and finance
```

- Pure computation module independent of Iced, SQLite and network access. No embedded web UI, Java runtime or external calculator.
- Integer centimes for storage; checked arithmetic and exact rational/fixed-point intermediate rates with legally specified rounding stages. Avoid binary floating point for fiscal results.
- Effective-dated rules and version identifiers; prevent overlapping ambiguous active versions. Missing rules block approval.
- Conceptual data entities: employment terms, payroll rubrics, rule versions, attendance records, periods, payroll runs, line items, approved snapshots, payment events, correction links and declaration records. Final schema depends on existing personnel/costing architecture after R1–R6; reuse existing tables where appropriate.
- Atomic validation, idempotent calculation and record creation, explicit correction/reversal, audit and reconciliation.
- Payroll-specific role permissions enforced in handlers, database operations, exports and UI. Separate viewing, editing, approving, payment recording and declaration access as appropriate to a small lab. Verify session and permissions before sensitive operations.
- Protect backups, exports and payroll files; verify recovery, migration and access controls. Never write sensitive information into logs, public issues, source fixtures or the repository.

## 9. Development roadmap (P — Paie)

| Phase | Deliverable and completion gate |
| --- | --- |
| P1 — Legal research | Verified effective-dated rule matrix, official references, declaration requirements, approved synthetic/reference test cases and unresolved questions. |
| P2 — Calculation engine | Pure Rust IRG, CNAS and employer-cost calculations, classification and rounding; validated against reference values and independently calculated cases. |
| P3 — Contracts | Integrate employment terms and remuneration history with the existing Personnel identity; effective dates and migration tests. |
| P4 — Time and attendance | Attendance, absences, leave and overtime; validated period inputs and applicable labour rules. |
| P5 — Rubrics | Structured, reviewed earnings, deductions, allowances and recurring/exceptional components; prevent illegal combinations. |
| P6 — Monthly workspace | Batch preview, editable variables, explanation of results, missing-input checks and clear status. |
| P7 — Approval and corrections | Explicit approval/closing, immutable snapshots, authorization, duplicate prevention and linked corrections. |
| P8 — Documents | Native PDF payslips, payroll register, certificates and print/export acceptance. |
| P9 — Payment | Amount due, advances, partial or full payment records, reversals and financial reconciliation. |
| P10 — Declarations | Verify and implement applicable DGI/CNAS reporting formats and totals; reviewed exports, no automatic filing. |
| P11 — Cost integration | Reviewed effective labour rates connected to existing production costing; no double counting or historical mutation. |
| P12 — Acceptance | Security, regression, migration, backup/restore and Windows tests; Algerian payroll professional review and pilot validation before release. |

### P1/P2 test strategy

Use the supplied historical DGI table as a candidate numerical regression reference after verifying provenance and reuse rights. Extract relevant numeric cases in a reproducible manner; do not commit the original PDF or Java/executable. Use independently derived synthetic fixtures where necessary.

Test threshold boundaries (including immediately below, at and above each threshold), first and additional abatements, special category eligibility, high incomes, zero and invalid inputs, fractional values, rounding and contribution bases. Verify the historic reference formula separately from any current rule version. Compare mismatches against primary legal sources rather than assuming the old software is correct. Include monthly versus exceptional remuneration, contribution-floor cases, period transitions, retroactive corrections, and reconciliation. The original historical payslips contain private employee information and are not authoritative test data.

## 10. Scope and release boundaries

Initial scope excludes biometric attendance, full general ledger/accounting ERP, automated bank transfers, government portal automation and complex enterprise HR management. Do not introduce additional runtime dependencies without a demonstrated need. No live payroll until applicable legal rules and outputs are reviewed and validated by a qualified Algerian payroll professional.

Development remains on dev, with coherent batches, one validation per batch, concise progress checkpoints and no unvalidated stable merge. Do not start P1 while R1–R6 remain active unless the owner explicitly changes priorities.

**Privacy:** the repository is public. Do not upload original owner-supplied payroll files, personal names, social security numbers, private identifiers, employee records, executable or proprietary source. Only public legal references, independently written code, appropriately licensed data and synthetic or genuinely anonymized fixtures may enter the repository.


## 11. Fiscal model for the laboratory — official-source register (11 December 2026)

This section extends payroll to business fiscal obligations. It is a design specification, not tax advice or an approved live rule pack. The pilot laboratory's legal form, registered activity and tax regime have not been established. Do not select a regime or tax rate by guessing from the word prothésiste. Ask for the accountant-confirmed classification before activating calculation.

### Official resources to retain as links

| Authority and document | Use |
| --- | --- |
| [DGI — codes fiscaux, annual editions](https://www.mfdgi.gov.dz/fr/legislation-fiscale/codes-fiscaux) and [2026 publication/download page](https://www.mfdgi.gov.dz/fr/a-propos/actu-fr/codes-fiscaux-fr) | CIDTA (IRG, IBS, IFU), CTCA (TVA), Code du timbre, Code des procédures fiscales. Download the applicable consolidated edition during P1 and check later amendments. |
| [DGI — Loi de finances 2026](https://www.mfdgi.gov.dz/fr/a-propos/actu-fr/publication-de-la-loi-de-finances-2026) | Effective dates, annual changes and new obligations. |
| [DGI — traitements et salaires](https://www.mfdgi.gov.dz/fr/particuliers/irg-traitements-et-salaires) | Payroll withholding, progressive schedule, abatements and employer reporting. Compare with historical DGI 2022 table supplied by owner. |
| [DGI — TVA](https://www.mfdgi.gov.dz/fr/professionnels/services-pro/regime-reel/la-taxe-sur-la-valeur-ajoutee) | Rates, exemptions, taxable base, chargeable event, input tax and filing. |
| [DGI — IFU](https://www.mfdgi.gov.dz/fr/professionnels/services-pro/regime-forfaitaire-unique/ifu) | Eligibility, excluded activities, rates, G12/G12 bis and employer obligations. |
| [DGI — BIC](https://www.mfdgi.gov.dz/fr/professionnels/services-pro/regime-reel/bic), [BNC](https://mfdgi.gov.dz/fr/professionnels/services-pro/regime-simplifie/le-regime-simplifie-bnc), [IBS](https://www.mfdgi.gov.dz/fr/professionnels/services-pro/regime-reel/ibs) | Different profit-tax regimes; not cumulative defaults. |
| [DGI — 2026 online filing notice](https://mfdgi.gov.dz/fr/a-propos/actu-fr/nouvelles-modalites-introduites-par-la-loi-de-finances-2026-en-matiere-de-souscription-des-declarations-fiscales) | Mandatory electronic filing for covered real/simplified-regime taxpayers at services equipped with Jibaya'tic. |
| [CNAS employer portal](https://teledeclaration.cnas.dz/) and [official user guide PDF](https://teledeclaration.cnas.dz/pdf/Guide%20TELE-DECLARATION.pdf) | Employer registration, contribution bases, DAC/DAS and export workflow. |
| [MTESS — labour legislation](https://www.mtess.gov.dz/fr/legislation-du-travail/) and [employment policy](https://www.mtess.gov.dz/fr/politique-nationale-de-lemploi/) | Working time, remuneration and employment-specific relief; decree 94-187 and subsequent amendments for contribution allocation. |
| [JORADP no. 35/1996 — decree 96-208, page 7](https://www.joradp.dz/FTP/Jo-Francais/1996/F1996035.pdf#page=7) | Social contribution base and genuine expense allowances; review ordonnance 95-01 and subsequent amendments. |
| [CASNOS — affiliation](https://www.casnos.com.dz/affiliation), [FAQ](https://www.casnos.com.dz/faq), [online services](https://eservices.casnos.com.dz/) | Self-employed registration, annual assessment, declarations and payments. |
| [JORADP no. 53/2026 — decree 26-257 of 15 July 2026](https://www.joradp.dz/FTP/JO-FRANCAIS/2026/F2026053.pdf) | Amends decree 15-289 (14 November 2015) for self-employed social security. Primary PDF could not be opened in this research session; obtain and verify full text during P1. |
| [JORADP no. 80/2005 — decree 05-468, starting page 16](https://www.joradp.dz/FTP/JO-FRANCAIS/2005/F2005080.pdf#page=16) | Required invoice, delivery note, transfer note and summary invoice rules; check current amendments. |
| [JORADP](https://www.joradp.dz/) — presidential decree 26-01 (January 2026), labour and social-security texts, current dental nomenclature | Obtain SNMG decree and any applicable professional pricing/reimbursement regulations; no verified universal laboratory price list found. |

Links and search-index excerpts were reviewed; not every linked PDF or consolidated article was accessible in full. Treat uninspected documents as research leads. Record the official document version, article/page, effective dates, retrieval date and verification status before shipping a rule. Do not commit copies without checking reuse rights.

### Tax regime and pricing model

| Item | Published general rule / working assumption | Applicability gate |
| --- | --- | --- |
| TVA | Standard 19%; reduced 9% under CTCA article 23; exemptions under applicable articles 8–13. IFU taxpayers do not separately charge TVA; invoices TTC. | Determine exact dental laboratory transaction classification and exemption/reduced-rate eligibility; medical acts are not automatically equivalent to laboratory manufacture. |
| IFU | General published threshold 8,000,000 DA for relevant eligible taxpayers; 5% production/sale of goods, 12% other activities and BNC. | Confirm legal form, registered activity, exclusions, turnover, regime election and any mixed activity. Do not presume laboratory qualifies or assign 5% automatically. |
| IRG business income | BIC real regime or BNC simplified regime where applicable; progressive income-tax rules, deductions and minimums to verify. | Separate owner's professional income from employee wage withholding. |
| IBS | Published general rates 19% production, 23% specified sectors, 26% other activities. | Only applicable entities and verified activity classification; do not apply to a sole trader by default. |
| Droit de timbre | Effective-dated rules for applicable cash receipts, thresholds, rounding and exemptions. | Obtain current Code du timbre article 100 and amendments; no rate approved here. |
| Training/apprenticeship taxes | DGI notes semiannual reporting obligations from 2026, including nil declarations where applicable. | Verify liability, workforce conditions, eligible expenditure, rates and deadlines. |

Use a laboratory fiscal profile: legal form, activity classification, effective dates, regime, tax identifiers, verified tax categories and accountant approval. Keep invoice-line HT, discounts, taxable base, TVA, TTC, stamp duty if applicable, payment and credit-note history separate. Preserve issued invoices with the applied rule snapshot. Track recoverable input TVA separately from non-recoverable purchase taxes in material and equipment costs. Record chargeable event (delivery for ordinary goods, receipt for ordinary services, subject to statutory exceptions) and payment method separately. No global default that blindly adds TVA to all cases.

### Social-security model: CNAS vs CASNOS

CNAS employees: working general split 9% employee, 25% employer, 0.5% social works as previously documented, with 34.5% aggregate; reconcile precise statutory allocations, employer relief, eligible bases and applicable exceptions against consolidated decree 94-187. Decree 96-208 identifies genuine expense allowances such as meal and transport reimbursements; legal qualification, not the label, controls contribution treatment. CNAS and IRG bases are independent.

CASNOS owner/self-employed: decree 26-257 is a new July 2026 research priority. Secondary summaries consistently report a 15% annual contribution (7.5% social insurance and 7.5% retirement), bounded by annual SNMG and twenty times annual SNMG, with additional rules concerning first affiliation years and wilaya-average contributions. At a 24,000 DA monthly SNMG, the simple statutory-bound illustration is 288,000–5,760,000 DA annual base and 43,200–864,000 DA annual contribution. These figures are provisional until the primary amended text, effective date, assessment method and exceptions are verified. The auto-entrepreneur option is not a default for a dental lab. Never calculate CASNOS as 15% of each invoice or deduct it from employee payslips. Track annual assessment, actual liabilities, instalments, payment evidence and optional monthly budget accrual separately. Do not classify an administrator account as self-employed just because of the software role.

### Price recommendations, fees and accounting

Keep production cost, overhead, target margin, recommended HT price, agreed price and tax-inclusive invoice total distinct. For a target margin on revenue, recommended HT = cost / (1 - margin), subject to validated inputs and rounding. A markup uses a different formula. Applicable turnover taxes may be modelled explicitly in estimated profitability without presenting them as separately collected TVA. Allocate actual labour and machine costs once; do not duplicate payroll or owner contributions in reports. Track tax reserves as estimates, separate from assessed liabilities and payments. No universal fee for crowns, bridges or dentures is established by this research; reimbursement nomenclature, dentist fees and the lab's B2B sale prices are distinct. Verify applicable legal price controls before offering any standard fee.

## 12. Four application account types — proposed authorization model

Source inspection at the current dev checkpoint confirms three existing role enum values: Admin, Secretary, Technician. Proposed fourth role: Accountant (French label Comptable). This is a future design decision, not an implemented migration. Distinguish application authorization from employment contract and tax/social-security status.

| Permission / workspace | Administrateur | Secrétaire | Technicien | Comptable |
| --- | --- | --- | --- | --- |
| Accounts, permissions, global settings | Manage | No | No | No |
| Orders, reception, delivery | Full | Operational | Assigned/authorized | Financial references only |
| Prescription, production, 3D, clinical files | Full | Existing authorized scope | Existing authorized scope | No clinical access by default |
| Stock and materials | Full | Existing operational scope | Authorized usage | Financial purchase/valuation records |
| Billing and payments | Full | Existing delegated operations | No sensitive financial access | Manage/reconcile |
| Contracts, salary and payroll | Full | No by default | No by default | Prepare/review |
| Fiscal and social declarations | Full | No by default | No | Prepare/review/export |
| Payroll closing, tax-profile approval, irreversible financial changes | Final approval | No | No | Submit for approval; explicit delegation only if later approved |
| Backup/restore, permission administration | Authorized admin only | No | No | No |
| Audit and financial reporting | Full | Own operational scope | Own operational scope | Relevant financial scope |

Preserve current legitimate operational permissions pending the detailed authorization audit. Accountant needs financial order references, quantities and invoice identifiers, not patient scans or clinical photos. Provide a restricted finance view instead of granting dossier access. A small laboratory may use admin for all duties; a separate accountant account is optional. No fifth account type or automatic external access implied. Accountant can be internal or external, but remote access is outside initial scope.

Migration: append a stable role key (proposed accountant); inspect SQLite CHECK constraints, account parsing, all exhaustive matches, page/menu routes, loading and backend permission gates, file/document/PDF export authorization, session invalidation, audit and role icons. Do not convert existing accounts or bypass permissions. Include a deny-by-default role matrix and tests for direct messages, queries, exports, stale sessions and privilege escalation. Use the existing Personnel identity linkage only if appropriate; do not require a fictitious employment contract for an external accountant. R1 remains unchanged.

## 13. Extended future milestones

P1–P12 remain the payroll sequence. Add the following fiscal work in a prerequisite-driven order, without assigning a release number:

- F1: official-source register, pilot classification and verified effective-dated fiscal/CNAS/CASNOS rule packs; coordinate with P1/P2.
- F2: laboratory tax profile and fourth account type with audited permissions, migration and secure finance-only workspace. Required before real payroll access by accountants.
- F3: implement the Algerian invoice specification in section 14: legal identities, mandatory transaction fields, individual and authorized consolidated invoices, TVA/stamp/credit-note treatment, payment events and purchase tax; validate current invoice requirements.
- F4: annual CASNOS and business-tax estimates, assessment/payment records, declarations and fiscal deadlines, without confusing accruals and actual liabilities.
- F5: financial reconciliation, pricing and profitability integration, accountant-reviewed exports and statutory reporting; avoid double counting.
- F6: legal, accountant, security, migration, historical-reproduction and Windows acceptance; verify all rule versions and the applicability of the 1 January 2027 financial-software requirements in section 14 before live use.

Do not start this implementation during R1–R6. No government portal credentials, private payroll records, binaries or unpublished personal information in public GitHub. No new runtime dependency is presumed.


## 14. Algerian invoicing (Facturation) — detailed future specification

Status: design and legal research checkpoint, not implemented or certified. The primary use case is B2B invoicing by a dental laboratory to dentists or dental practices. Confirm the laboratory's legal form, registered activity and tax regime before enabling live issuance. No general TVA rate or mandatory laboratory price list is assumed.

### 14.1 Official legal references

- [Loi n° 04-02 du 23 juin 2004, modifiée et complétée](https://www.dcwguelma.dz/fr/images/textes_reglementaires/recueils/2019/LOI%2004-02%20MODIFIE%20ET%20COMPLETE.pdf), commercial practices, including invoice obligations and article 34 concerning omissions such as NIF.
- [Décret exécutif n° 05-468 du 10 décembre 2005 — Ministry of Commerce PDF](https://www.commerce.gov.dz/fr/telecharger/reglementation/283/article), particularly articles 2–11: invoice, delivery note, transfer note and summary invoice requirements.
- [Ministry of Commerce — official invoicing FAQ](https://www.commerce.gov.dz/fr/questions-frequentes/themes/facture), including prior authorization for qualifying monthly summary invoices.
- [Loi de finances 2026 — official Customs PDF](https://www.douane.gov.dz/IMG/pdf/loi_de_finance_2026.pdf), including new financial-software provisions effective 1 January 2027, subject to applicability and implementing texts.
- [DGI — annual fiscal codes](https://www.mfdgi.gov.dz/fr/a-propos/actu-fr/codes-fiscaux-fr), current CTCA, CIDTA, Code du timbre and procedures.

Recheck consolidated legislation, amendments and implementing texts at F1/F3/F6. Some source PDFs in the earlier research were available as extracted text rather than rendered pages. Exact legal applicability and compliance evidence remain acceptance gates, not established certification.

### 14.2 Invoice data and presentation

Reuse existing laboratory, dentist/customer, order, delivery, price, payment and invoice entities; add missing fields through compatible migrations only when implementation starts. Invoice issuance must validate the applicable statutory fields. Store a historical snapshot of supplier/customer identities, line descriptions, tax regime, rates, amounts and rule version so subsequent edits to profiles do not alter issued documents.

| Field | Supplier/laboratory | Buyer/dentist |
| --- | --- | --- |
| Name or raison sociale | Required | Required |
| Professional address | Required | Required |
| Telephone, fax, email | As required/applicable | As required/applicable |
| Legal form and activity | As applicable | As applicable |
| NIF | Required as applicable under current law | Required as applicable under current law |
| NIS | As required/applicable | As required/applicable |
| RC or legally applicable registration | Verify professional status | Verify professional status |
| Capital social | Where applicable | Not generally required |

Do not force a dentist or regulated professional to invent a commercial registration number if their legal status does not require one. Verify the correct alternative identification and exception. Unknown data must be explicitly incomplete, not replaced with dummy values in a real invoice.

Transaction/document requirements:

- Unique chronological invoice number and issue date; no automatic reuse or silent renumbering.
- Accurate designation and quantity of goods/services; unit prices HT, line totals HT, applicable taxes, discounts and additional charges, total HT and total TTC or applicable tax-inclusive treatment.
- Final amount in figures and French words, including centimes when applicable, consistently derived from the same amount.
- Payment method, payment/settlement date and agreed due date as applicable; distinguish anticipated payment from actual payment. Do not invent a payment date for unpaid invoices.
- Seller stamp and signature where required; verify any electronic-invoice exceptions and conditions. Do not generate a fictitious official stamp.
- Clear document type (Facture, Avoir, Bon de livraison, Facture récapitulative where authorized), currency DZD, order/delivery references for traceability and page numbering for multipage invoices.
- Customer-facing documents must not expose internal costs, profit margins, salaries, CNAS/CASNOS amounts or unnecessary patient-identifying information.

Illustrative synthetic arithmetic only: 2 crowns at 8,000 DA + 1 bridge at 24,000 DA + 1 denture at 18,000 DA = 58,000 DA HT. At a hypothetical applicable 19% TVA, tax is 11,020 DA and TTC is 69,020 DA, written "soixante-neuf mille vingt dinars algériens". This does not establish a dental laboratory TVA rate or recommended tariff.

### 14.3 TVA, fees and payment treatment

- TVA: show separately only if legally applicable; use verified rate/exemption categories and legally appropriate invoice wording.
- IFU: tax-inclusive invoicing without separately charging TVA, where this regime actually applies.
- Droit de timbre: evaluate legally applicable cash-payment rules, thresholds, exemptions and rounding; handle mixed and partial payments only under verified rules. Do not automatically levy a stamp charge on every invoice.
- Discounts and applicable charges must reconcile to the invoice total.
- CNAS, CASNOS, IRG, IBS and IFU liabilities are internal fiscal/social obligations, not automatically additional customer invoice lines.
- Preserve the agreed price separately from cost estimates, recommended price and actual payments. No silent repricing of issued invoices.

### 14.4 Individual and monthly consolidated billing

Each independently manufactured prosthesis retains its own permanent order reference, production history and delivery dates. One invoice may contain several eligible order/delivery lines without combining the underlying production identities.

Support individual invoices and a monthly facture récapitulative only when legally authorized. Ministry guidance identifies prior authorization by the Direction de Wilaya du Commerce and a threshold of at least three qualifying commercial transactions per week with the same customer. Verify the exact scope (including whether the laboratory's operations qualify), transaction frequency, authorization, delivery-note contents and applicable deadlines before activating consolidated invoicing. Store authorization evidence and validity, with explicit enablement rather than automatic eligibility.

Use existing delivery records/bon de livraison with traceable references. Prevent duplicate billing of the same delivered quantity, preserve corrections and credit notes, and reconcile consolidated invoices with all covered deliveries. Do not treat a monthly customer statement as a legally issued consolidated invoice unless all requirements are met.

### 14.5 Financial-software requirements from 1 January 2027

The Loi de finances 2026 introduces provisions concerning certain computerized accounting/cash-register systems from 1 January 2027. Verify which systems and taxpayers are covered, transitional arrangements, implementing texts, software-editor attestations or certification obligations, and required evidence. Do not claim Novalab is certified or legally compliant solely because it implements safeguards.

Design for:

- Durable chronological issuance and transactional numbering, with concurrent issuance and failure recovery tested.
- Issued invoice and payment history that cannot be silently edited or deleted via normal application actions. Preserve draft vs issued vs corrected states; use linked cancellation/credit-note/reversal events where lawful.
- Auditable changes (actor, time, reason, before/after or event details); integrity and tamper-evidence appropriate to verified obligations; controlled administrative access.
- Secure backup, archive, retention and reproducible export of historical documents and calculation snapshots, including restored and migrated databases. Verify statutory retention periods and required formats rather than inventing them.
- Separation of invoice, payment, financial reconciliation and fiscal declaration states.
- Accountant-specific authorization per section 12; ensure financial exports do not disclose clinical files and that accounting access does not confer account-administration privileges.
- Determine whether formal editor documentation, attestation or external certification is required. Obtain appropriate legal/accountant review and evidence before enabling or advertising a compliant financial/cash-register mode.

### 14.6 Acceptance gates for F3 and F6

Test real-regime, reduced/exempt where verified, and IFU invoice variants; French amount-in-words including centimes; rounding; discount and credit-note reconciliation; cash vs noncash and partial payments; missing legally required identities; valid and invalid consolidated authorization; duplicate billing prevention; historic profile/rate edits; numbering across failures and concurrent issuance; role authorization; audit integrity and backup restoration. Validate multipage A4 PDF/native printing using synthetic data. Review with an Algerian accounting professional and verify the 2027 software obligations before production use.

This section is future work only. No invoice or payroll code, release, migration or current R1 checkpoint changes are authorized by adding this documentation.

### 14.7 Everyday customer statements
Use Relevé de travaux as the operator's routine printable document from Comptes clients. It is not a fiscal invoice and never substitutes for legally required invoicing. Include recorded invoice totals and allocated payments, outstanding billed balance, unapplied advances, and delivered unbilled work with agreed prices or explicit unknown amounts. Keep pending work separate from posted debt. Same authoritative records, no hidden transactions, duplicate accounting or changes to historical invoice numbering. Official invoice tools remain accessible to authorized users and later to Comptable; statutory issuance remains subject to section 14 acceptance gates. Initial statement covers all history; period selection and detailed accounting reconciliation are future refinements.
