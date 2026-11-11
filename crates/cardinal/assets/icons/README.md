# Service icons

Curated SVG icons for system design and cloud architecture diagrams.
`manifest.json` lists every icon (`id`, `set`, `label`, `category`, `file`, `color`).
Files live at `<set>/<id>.svg`, with `<set>` one of `aws`, `azure`, `gcp`, `brands`.

The SVGs are copied unmodified from the upstream packages, except that the XML
declaration, XML comments and `<metadata>` blocks were stripped. No icon was
redrawn, cropped, recolored or reshaped.

| Set      | Count | Source                                   | Version / date                      |
| -------- | ----- | ---------------------------------------- | ----------------------------------- |
| `aws`    | 65    | AWS Architecture Icons asset package     | release 07312026 (2026 Q3)          |
| `azure`  | 63    | Azure Public Service Icons               | V25 (page updated November 2026)    |
| `gcp`    | 52    | Google Cloud core product + legacy icons | core zip 2025-08-21; legacy zip 2021 |
| `brands` | 119   | Simple Icons (npm `simple-icons`)        | 16.37.0 (published 2026-11-08)      |

Downloaded 2026-11-11.

## Sources

- AWS: <https://aws.amazon.com/architecture/icons/>
  - Package: `https://d1.awsstatic.com/onedam/marketing-channels/website/public/shared/architecture-icon-release/Icon-package_07312026.5846e92413caa21490223536cc97f1269e44fa92.zip`
  - Variant used: `Architecture-Service-Icons_07312026/Arch_*/64/Arch_<Service>_64.svg`.
- Azure: <https://learn.microsoft.com/azure/architecture/icons/>
  - Package: `https://arch-center.azureedge.net/icons/Azure_Public_Service_Icons_V25.zip`
  - Variant used: `Icons/<category>/<n>-icon-service-<Service>.svg` (18x18 viewBox, the only size shipped).
- Google Cloud: <https://cloud.google.com/icons>
  - Core products (new 2025 iconography): `https://services.google.com/fh/files/misc/core-products-icons.zip`,
    variant `Unique Icons/<Product>/SVG/*-512-color*.svg`. Used for Compute Engine, GKE, Cloud Run,
    Cloud Storage, Cloud SQL, AlloyDB, Spanner, BigQuery, Looker, Vertex AI, Apigee and
    Security Command Center.
  - Every other GCP service comes from the legacy console icons
    (`https://services.google.com/fh/files/misc/google-cloud-legacy-icons.zip`), because Google
    publishes new-style icons only for the core products above (other services use generic
    category icons in the new system). The two styles differ visually.
- Simple Icons: <https://simpleicons.org/>, <https://github.com/simple-icons/simple-icons>
  - Package: `https://registry.npmjs.org/simple-icons/-/simple-icons-16.37.0.tgz`
  - Brand colors in the manifest come from the package's `data/simple-icons.json` (`hex`).
    The SVGs are single-path monochrome glyphs; fill them with `color` when rendering.

## Usage terms

### AWS

> "We allow customers and partners to use these toolkits and assets to create architecture
> diagrams." (<https://aws.amazon.com/architecture/icons/>)

The page also notes that the icons are available in third-party diagramming tools. It has no
explicit redistribution clause, attribution requirement or trademark section. AWS service names
and icons are trademarks of Amazon.com, Inc. or its affiliates. Use them only to depict the AWS
service they represent.

### Microsoft Azure

> "Microsoft permits the use of these icons in architectural diagrams, training materials, or
> documentation. You can copy, distribute, and display the icons only for the permitted use unless
> granted explicit permission by Microsoft. Microsoft reserves all other rights."
> (<https://learn.microsoft.com/azure/architecture/icons/#icon-terms>)

Do's and don'ts from the same page and the bundled `Azure_Icons_FAQ.pdf`:

- Don't crop, flip, rotate, distort or otherwise change the shape of an icon.
- Don't use Microsoft product icons to represent your own product or service.
- Show the full service name near the icon (the manifest `label` is meant for this).

Distribution is limited to the permitted use: shipping these icons is fine only while they are
offered for building architecture diagrams.

### Google Cloud

> "Welcome to the official library for Google Cloud product icons. Here you can find the Google
> Cloud product icons you need for your diagrams, technical documentation, and more."
> (<https://cloud.google.com/icons>)

The page publishes no other license text, redistribution clause or attribution requirement.
Google Cloud product names and icons are trademarks of Google LLC. Use them only to depict the
corresponding Google Cloud product.

### Simple Icons (`brands/`)

The Simple Icons project and its data are released under CC0 1.0
(<https://github.com/simple-icons/simple-icons/blob/develop/LICENSE.md>). Per the project's
disclaimer (<https://github.com/simple-icons/simple-icons/blob/develop/DISCLAIMER.md>), that does
not imply every icon is CC0, and **all brand marks remain trademarks of their respective
owners**. Users are asked to follow each brand's guidelines and obtain any needed permissions.
The logos here are for identifying the products in diagrams only, never to imply endorsement.

Icons whose upstream data declares a license other than CC0 (attribution kept here):

| Icon                                                                                          | License       | Attribution / guidelines                                              |
| --------------------------------------------------------------------------------------------- | ------------- | --------------------------------------------------------------------- |
| `apache`, `apachecassandra`, `apachekafka`, `apachehadoop`, `apachespark`, `apacheflink`, `apacheairflow` | Apache-2.0    | (c) The Apache Software Foundation; <https://www.apache.org/foundation/marks> |
| `rust`                                                                                        | CC-BY-SA-4.0  | Rust logo by the Rust project; <https://www.rust-lang.org/policies/media-guide> |
| `jenkins`                                                                                     | CC-BY-SA-3.0  | Jenkins logo by the Jenkins project; <https://www.jenkins.io/press/>  |
| `git`                                                                                         | CC-BY-3.0     | Git logo by Jason Long                                                |
| `opentelemetry`                                                                               | CC-BY-4.0     | (c) OpenTelemetry Authors / CNCF; <https://cncf-branding.netlify.app/projects/opentelemetry/> |
| `android`                                                                                     | CC-BY-3.0     | The Android robot is reproduced or modified from work created and shared by Google and used according to terms described in the Creative Commons 3.0 Attribution License. |
| `openjdk`                                                                                     | BSD-3-Clause  | (c) Oracle and/or its affiliates                                      |
| `dotnet`                                                                                      | CC0-1.0       | <https://github.com/dotnet/brand>                                     |

Deliberately excluded: `letsencrypt` (CC-BY-NC-4.0), `vuedotjs` (CC-BY-NC-SA-4.0) and
`keycloak` (custom terms). Not present in Simple Icons 16.37.0, so not included
(mostly removed upstream): Slack, Twilio, SendGrid, OpenAI, Heroku, Microsoft Windows and Java.
