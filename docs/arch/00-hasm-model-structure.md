# HASM Model Database Structure

This document defines the storage layout, relational database schema (`hasm.db`), and the in-memory Rust domain model for the Human Activity Structuring Model (HASM).

---

## 1. Overview & Storage Architecture

The HASM model represents subjective human experiences, facts, persons, and relationships (links) through four primary entity types:

* **PERSON**: Core identity unit within the HASM model.
* **EXPERIENCE**: Subjective timeline branch and contextual container for facts.
* **FACT**: Concrete historical event bounded by time.
* **LINK**: Directed relationship connecting any two entities.

All four entity types additionally expose **`link: string[]`** for related external
pages (SNS posts, websites, Google Maps, etc.). This URL array is independent of
the graph entity `LINK`, `link_ids`/`linkIds`, and `related_ids`/`relatedIds`.

To achieve clean separation between human-readable content and structural metadata, HASM uses a hybrid persistence architecture:

1. **Local File System (HASM Markdown & Assets)**: Large text contents, detailed descriptions, and media assets are stored as standard Markdown files (`main.md`) and asset directories (`assets/`). This ensures offline accessibility, compatibility with external text editors, and seamless version control via Git.
2. **Relational Database (`hasm.db`)**: High-performance metadata, structural foreign key relationships, junction tables, and entity indices are managed within a local SQLite database (`hasm.db`).

### Workspace Storage Layout

```
my.hasm/
  |-- hasm.db
  |-- .hasm/deleted/       (recoverable confirmed-deletion archives)
  |-- EXPERIENCE/
  |   `-- {UUID}/
  |       |-- main.md (HASM Markdown)
  |       `-- assets/ (Images and media files)
  |-- FACT/
  |   `-- {UUID}/
  |       |-- main.md (HASM Markdown)
  |       `-- assets/
  |-- LINK/
  |   `-- {UUID}/
  |       |-- main.md (HASM Markdown)
  |       `-- assets/
  `-- PERSON/
      `-- {UUID}/
          |-- main.md (HASM Markdown)
          `-- assets/

```

Confirmed entity deletion stores original entity folders, including Markdown and
assets, and original database rows under a unique `.hasm/deleted/` operation
directory. This archive is outside the synchronized entity directories and is
not an automatic restore interface. See [SEQ-04](./13-SEQ-04_Entity_Editing.md#confirmed-deletion-and-archive).

FACT/EXPERIENCE conversion uses the same archive location with an optional
conversion journal state and unchanged entity schemas. Keeping the source creates
a new target UUID and extends related LINK endpoints; archiving the source keeps
its UUID in the other entity folder/table and retains its complete original row
and files outside synchronized directories. FACT memberships map to EXPERIENCE
parents and vice versa; incompatible dates or multiple people remain recoverable
in the original/archive. Dependent or directly owned EXPERIENCEs cannot be
archived by conversion. The current command implementation prefers `main.db`
(with the existing `hasm.db` fallback) and persists relationships as JSON UUID
arrays in rows; conversion does not introduce the conceptual junction tables.
Recovery runs before folder synchronization. See
[SEQ-04 conversion](./13-SEQ-04_Entity_Editing.md#fact--experience-conversion).

---

## 2. Relational Database Model (`hasm.db`)

The SQLite database (`hasm.db`) maintains structural metadata and many-to-many junction tables (`EXPERIENCE_TREE`, `FACT_EXPERIENCE`, `LINK_RELATION`) to enable fast querying and graph traversals.

### Entity Relationship Diagram (ERD)

```mermaid
erDiagram
    PERSON {
        TEXT person_id PK "UUID"
        TEXT life_experience_id FK "UUID"
        TEXT person_name
        TEXT person_description
        TEXT link "JSON array of external URL strings; default []"
        INTEGER security_level
    }

    EXPERIENCE {
        TEXT experience_id PK "UUID"
        TEXT experience_name
        TEXT experience_description
        TEXT link "JSON array of external URL strings; default []"
        INTEGER security_level
    }

    EXPERIENCE_TREE {
        TEXT parent_id PK "UUID (EXPERIENCE.experience_id)"
        TEXT child_id PK "UUID (EXPERIENCE.experience_id)"
    }

    FACT {
        TEXT fact_id PK "UUID"
        TEXT fact_name
        TEXT fact_description
        TEXT link "JSON array of external URL strings; default []"
        TEXT occurred_at "ISO8601 occurrence timestamp"
        TEXT start_time "ISO8601 Datetime"
        TEXT end_time "ISO8601 Datetime"
        INTEGER security_level
    }

    FACT_EXPERIENCE {
        TEXT fact_id PK "UUID (FACT.fact_id)"
        TEXT experience_id PK "UUID (EXPERIENCE.experience_id)"
    }

    LINK {
        TEXT link_id PK "UUID"
        TEXT link_type
        TEXT link_description
        TEXT link "JSON array of external URL strings; default []"
        TEXT origin_entity_type "PERSON | EXPERIENCE | FACT"
        TEXT origin_entity_id "UUID"
        TEXT target_entity_type "PERSON | EXPERIENCE | FACT"
        TEXT target_entity_id "UUID"
        INTEGER security_level
    }

    LINK_RELATION {
        TEXT link_id PK "UUID (LINK.link_id)"
        TEXT related_link_id PK "UUID (LINK.link_id)"
    }

    PERSON ||--|| EXPERIENCE : "owns life experience"
    EXPERIENCE ||--o{ EXPERIENCE_TREE : "parent branch"
    EXPERIENCE ||--o{ EXPERIENCE_TREE : "child branch"
    FACT ||--o{ FACT_EXPERIENCE : "belongs to"
    EXPERIENCE ||--o{ FACT_EXPERIENCE : "contains"
    PERSON ||..o{ LINK : "origin or target"
    EXPERIENCE ||..o{ LINK : "origin or target"
    FACT ||..o{ LINK : "origin or target"
    LINK ||--o{ LINK_RELATION : "symmetrical relation"

```

---

### Detailed Schema Definitions

#### Shared external-page field: `link`

Every PERSON, EXPERIENCE, FACT, and LINK has `link: Vec<String>` in Rust and
`link: string[]` in JSON/IPC. In each corresponding SQLite table, the column is
`link TEXT NOT NULL DEFAULT '[]'`, storing a JSON array, not comma-delimited text.
For example:

```json
{
  "link": [
    "https://x.com/example/status/123",
    "https://www.google.com/maps/place/Tokyo",
    "https://example.org/article?source=hasm#section"
  ]
}
```

* Arrays preserve input order and complete URL strings, including query and
  fragment. An empty array is valid; no external reference is mandatory.
* Each item must be an absolute HTTP(S) URL with a host, without embedded
  credentials or whitespace. Unsafe schemes, malformed items, and non-array
  storage are explicit errors, never silently replaced with an empty array.
* New workspace scaffolding and existing-workspace opens share
  `service::ensure_schema`. Its transactional, idempotent migration adds the
  column only if absent, preserving existing rows and graph relationships.
* The implemented database is `main.db`; legacy `hasm.db` is supported by the
  existing compatibility path. New scaffolding initializes both with the field.
  Missing fields in legacy serialized entities/creation requests default to `[]`.
* Detail getters, all four typed saves, creation commands, and whole-model
  read/save include the field. URLs are metadata, not Markdown assets or graph
  edges. Saving references does not download assets or validate reachability.
* Ticket display fetches the validated page HTML in Rust, parses a same-origin
  `rel=icon` from its head, and may fall back to that origin's `/favicon.ico`.
  The bounded request rejects private-network targets and cross-origin
  redirects, sends no referrer, and uses no third-party favicon service.
* Entity pages display the returned data URI before external-link text, falling
 back to local, theme-aware X, Google, Google Maps, or generic web icons based
 on the parsed hostname. Opening a valid reference uses the OS browser through
 the Tauri opener plugin, with visible errors.

#### PERSON

Primary unit representing an individual. Every `PERSON` owns one mandatory root branch specified by `life_experience_id`.

* **`person_id`** (*UUID, Primary Key*): Unique identifier for the person.
* **`life_experience_id`** (*UUID, Foreign Key*): Root `EXPERIENCE` ID representing the individual's entire life stream.
* **`person_name`** (*TEXT*): Name or handle of the person.
* **`person_description`** (*TEXT*): Short overview or summary.
* **`security_level`** (*INTEGER*): Access control level ($0 \le \text{level} \le 5$).

New-model initialization stores the required birth date in the implemented
`person.birthday` field (`YYYY-MM-DD`). In the same creation transaction, it
creates an owned Life EXPERIENCE through `experience.person_id` and a birth date
FACT with `occurred_at` equal to the exact date, `experience_ids` containing the
Life EXPERIENCE, and `person_ids` containing the PERSON. These existing
`main.db` fields implement the bootstrap without a schema change; see
[SEQ-08](./17-SEQ-08_EntityCreation.md) for confirmation and rollback behavior.

#### EXPERIENCE

Represent subjective contextual groupings of facts (e.g., projects, education periods, career milestones).

* **`experience_id`** (*UUID, Primary Key*): Unique identifier for the experience.
* **`experience_name`** (*TEXT*): Title of the experience.
* **`experience_description`** (*TEXT*): Overview of the experience stream.
* **`security_level`** (*INTEGER*): Access control level.

##### `EXPERIENCE_TREE` (Junction Table)

Models Git-like branching and parent-child hierarchies between experience streams.

* **`parent_id`** (*UUID, PK, FK*): Base `EXPERIENCE` from which branching originates.
* **`child_id`** (*UUID, PK, FK*): Dependent `EXPERIENCE` affected by or branching off the parent.

#### FACT

**Implemented timing contract:** `occurred_at` / JSON `occurredAt` is the
start; `end_time` / JSON `endTime` is an additive string field with serde
default `""`. The actual SQLite table previously stored only `occurred_at`;
creation end values appeared only in the initial Markdown Field/Value table.
The approved compatibility change adds `end_time TEXT NOT NULL DEFAULT ''`
through the shared transactional, column-inspected `ensure_schema` path.
Existing rows and missing serialized fields remain readable as Instant FACTs;
legacy Markdown prose is not parsed or rewritten to infer an interval.
No mode flag, new table, relationship, or FACT UUID is introduced.
Equal normalized timestamps (or a missing end) mean Instant; ordered distinct
bounds mean Interval. Creation persists both values; typed/whole-model saves
and reads round-trip the end, and metadata-only saves normalize missing ends
to the start. Conversion to FACT and the birth bootstrap initialize equal
bounds. Archived original rows already capture all columns, including the end.
See [timing requirements](../req/13-REQ-04_Entity_Editing.md).

Concrete events or occurrences anchored in time.

* **`fact_id`** (*UUID, Primary Key*): Unique identifier for the fact.
* **`fact_name`** (*TEXT*): Short summary of the fact.
* **`fact_description`** (*TEXT*): Detailed factual description.
* **`occurred_at`** (*TEXT*): ISO8601 occurrence timestamp used to order FACT commits along the visualizer Z-axis.
* **`start_time`** (*TEXT*): ISO8601 timestamp for event start.
* **`end_time`** (*TEXT*): ISO8601 timestamp for event completion (optional).
* **`security_level`** (*INTEGER*): Access control level.

##### `FACT_EXPERIENCE` (Junction Table)

Maps facts onto experience timelines (many-to-many relationship).

* **`fact_id`** (*UUID, PK, FK*): Reference to the associated `FACT`.
* **`experience_id`** (*UUID, PK, FK*): Reference to the containing `EXPERIENCE`.

#### LINK

Polymorphic directed relationship connecting any two entities (`PERSON`, `EXPERIENCE`, or `FACT`).

* **`link_id`** (*UUID, Primary Key*): Unique identifier for the link.
* **`link_type`** (*TEXT*): Categorical relationship type (e.g., `"causes"`, `"references"`, `"mentors"`).
* **`link_description`** (*TEXT*): Contextual explanation of the relationship.
* **`origin_entity_type`** (*TEXT*): Source entity classification (`"Person"`, `"Experience"`, or `"Fact"`).
* **`origin_entity_id`** (*UUID*): Target ID of the source entity.
* **`target_entity_type`** (*TEXT*): Destination entity classification (`"Person"`, `"Experience"`, or `"Fact"`).
* **`target_entity_id`** (*UUID*): Target ID of the destination entity.
* **`security_level`** (*INTEGER*): Access control level.

##### `LINK_RELATION` (Junction Table)

Associates inverse or reciprocal link pairs (e.g., `"refers"` and `"is referred by"`) without enforcing inherent directionality. Facilitates atomic cascading deletions.

* **`link_id`** (*UUID, PK, FK*): Primary link identifier.
* **`related_link_id`** (*UUID, PK, FK*): Reciprocal or associated link identifier.

### Indexes and Storage Engine Settings

The implemented `main.db` schema (`service::ensure_schema`) creates the following indexes so that a 60,000-entity package can be listed without materializing a temporary sort B-tree. Each expression index matches the corresponding entity list `ORDER BY` key exactly.

| Index | Definition | Purpose |
| --- | --- | --- |
| `idx_person_sort` | `person(COALESCE(NULLIF(person_name, ''), person_id))` | Index-ordered PERSON listing. |
| `idx_experience_sort` | `experience(COALESCE(NULLIF(experience_name, ''), experience_id))` | Index-ordered EXPERIENCE listing. |
| `idx_fact_sort` | `fact(COALESCE(NULLIF(fact_name, ''), fact_id))` | Index-ordered FACT listing. |
| `idx_link_sort` | `link(COALESCE(NULLIF(link_name, ''), link_id))` | Index-ordered LINK listing. |
| `idx_experience_person` | `experience(person_id)` | Owner lookup and cascade scans. |

Every connection opened by `service::open_connection` applies `journal_mode = WAL`, `synchronous = NORMAL`, `temp_store = MEMORY`, and `cache_size = -65536` before running any statement, so folder bootstrap inserts do not pay a full fsync per row.

**Experience ownership.** `experience.person_id` carries the nil-UUID owner placeholder for folder-only entities that are bootstrapped before their owning PERSON is known. It therefore declares no SQL foreign key, and `foreign_keys` enforcement is left disabled; ownership validity is enforced in the Rust domain layer.
Display resolves non-nil owners recursively through all parent EXPERIENCEs without
writing inherited owners back to the database.

---

## 3. In-Memory Rust Domain Model

While SQLite relies on junction tables (`EXPERIENCE_TREE`, `FACT_EXPERIENCE`, `LINK_RELATION`), the in-memory Rust Domain Model simplifies graph traversal by directly embedding ID lists (`Vec<Uuid>`) into each core struct.

All core entities implement the `Verifiable` trait to enforce domain rules (such as non-empty names, valid security levels, $t_{\text{start}} \le t_{\text{end}}$ time constraints, and self-loop link prevention) prior to database persistence.

### Domain Class Diagram

```mermaid
classDiagram
    class Verifiable {
        <<trait>>
        +verify() Result~(), EntityValidationError~
    }

    class HasmModel {
        +PathBuf local_path
        +Vec~Person~ people
        +Vec~Experience~ experiences
        +Vec~Fact~ facts
        +Vec~Link~ links
        +new(local_path) HasmModel
        +verify_storage() VerificationResult
        +verify_domain_rules() Vec~(EntityType, Uuid, EntityValidationError)~
        +add_person(person: Person)
        +add_experience(experience: Experience)
        +add_fact(fact: Fact)
        +add_link(link: Link)
        +get_person_uuids() Vec~Uuid~
        +get_experience_uuids() Vec~Uuid~
        +get_fact_uuids() Vec~Uuid~
        +get_link_uuids() Vec~Uuid~
        +get_all_uuids() HashSet~Uuid~
        +find_person_by_id(id: Uuid) Option~Person~
        +find_experience_by_id(id: Uuid) Option~Experience~
        +find_fact_by_id(id: Uuid) Option~Fact~
        +find_link_by_id(id: Uuid) Option~Link~
        +total_entity_count() usize
    }

    class VerificationResult {
        +Vec~(EntityType, Uuid)~ missing_entities
        +Vec~(EntityType, Uuid)~ unreferenced_entities
        +has_fatal_error() bool
    }

    class Person {
        +Vec~String~ link
        +Uuid person_id
        +Uuid life_experience_id
        +String person_name
        +String person_description
        +i32 security_level
        +new(name, desc, life_exp_id, sec_level) Person
        +verify() Result~(), EntityValidationError~
    }

    class Experience {
        +Vec~String~ link
        +Uuid experience_id
        +String experience_name
        +String experience_description
        +i32 security_level
        +Vec~Uuid~ parent_ids
        +Vec~Uuid~ child_ids
        +Vec~Uuid~ fact_ids
        +new(name, desc, sec_level) Experience
        +verify() Result~(), EntityValidationError~
    }

    class Fact {
        +Vec~String~ link
        +Uuid fact_id
        +String fact_name
        +String fact_description
        +Option~DateTime~ start_time
        +Option~DateTime~ end_time
        +i32 security_level
        +Vec~Uuid~ experience_ids
        +new(name, desc, start, end, sec_level) Fact
        +verify() Result~(), EntityValidationError~
    }

    class EntityType {
        <<enumeration>>
        Person
        Experience
        Fact
        Link
    }

    class Link {
        +Vec~String~ link
        +Uuid link_id
        +String link_type
        +String link_description
        +EntityType origin_entity_type
        +Uuid origin_entity_id
        +EntityType target_entity_type
        +Uuid target_entity_id
        +i32 security_level
        +Vec~Uuid~ related_link_ids
        +new(type, desc, origin_type, origin_id, target_type, target_id, sec_level) Link
        +verify() Result~(), EntityValidationError~
    }

    Verifiable <|.. Person : implements
    Verifiable <|.. Experience : implements
    Verifiable <|.. Fact : implements
    Verifiable <|.. Link : implements

    HasmModel "1" *-- "many" Person
    HasmModel "1" *-- "many" Experience
    HasmModel "1" *-- "many" Fact
    HasmModel "1" *-- "many" Link
    HasmModel ..> VerificationResult : returns
    Link ..> EntityType : uses