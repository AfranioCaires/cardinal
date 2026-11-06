# Text format

Cardinal can describe a **conceptual** model (Heuser notation) or a **logical** model as plain text. The same text can be:

- parsed (`dsl::parse`) into a new diagram, with the elements laid out on a grid;
- applied to an existing diagram (`dsl::apply`). Elements that already exist keep their position, style and line geometry, and only new ones are placed (`dsl::place_new`);
- printed from a diagram (`dsl::print`) in **canonical** form, so `print → parse → print` gives back the same text.

The text says **what** the model is, not where things go. Positions, colours and fonts live in the diagram, not in the text.

## Lexical rules

- Keywords ignore case and accents.
- Every keyword also has a Portuguese spelling (`entidade`, `relacionamento`, `tabela`…), so text written for brModelo still parses. `print` always writes the English keywords.
- A **name** is either one word (Unicode letters, digits and `_`, such as `Employee` or `fk_Customer_Id`) or quoted text (`"Legal Person"`). Quote a name that matches a keyword (`"pk"`).
- **Strings** use double quotes and accept the escapes `\n`, `\t`, `\r`, `\"` and `\\`.
- Comments are `// to the end of the line` and `/* block */`.
- `;` ends a declaration, and `{ }` encloses a block.
- A cardinality is `(min,max)`: min is `0` or `1`, max is `1` or `n` (`N` and `*` also mean `n`).

## Header

```
model conceptual "Store" author "Ana" note "Draft for review"
```

The form is `model conceptual|logical NAME [author TEXT] [note TEXT]`. Without a header, the kind comes from the content: tables mean logical, entities mean conceptual. Mixing both kinds in one text is an error.

## Common clauses

Most declarations accept these right after the name:

- `note TEXT`: a note on the element;
- `description TEXT`: the data dictionary entry.

## Conceptual model

### Entities and attributes

```
entity Customer description "Whoever buys from the store" {
  *Id: INT;                     // * = identifier
  Name: VARCHAR(80);
  ?Nickname;                    // ? = optional
  Phone (1,n);                  // (min,max) = multivalued
  Address {                     // block = composite attribute
    Street;
    City note "no abbreviations";
  }
}
entity Standalone;              // entity without attributes
```

An attribute is `[*][?]NAME [(min,max)] [: TYPE] [clauses] [{ sub-attributes }]`. The type is either a word with optional arguments (`DECIMAL(10,2)`) or a string (`: "char varying"`).

### Relationships

```
relationship Places (Customer (1,1), Order (0,n));
relationship Contains (Order (0,n), Product (0,n)) {
  Quantity: INT;
}
relationship Manages (Employee (0,1) as manager,
                      Employee (0,n) as report);
```

Each participant is `ENTITY (min,max) [as ROLE]`. The cardinality sits **on the entity's side** (Heuser): `Customer (1,1)` means each order is placed by exactly one customer. A ternary or higher relationship simply has more participants. A self-relationship repeats the entity, preferably with roles.

### Associative entities

```
associative Enrollment (Student (0,n), Class (0,n)) relationship Attends {
  Grade: DECIMAL(4,2);
}
```

The form is `associative NAME (participants) [relationship INNER_NAME] [clauses] [{ attributes }]`. An associative entity can take part in other relationships like any entity.

### Specializations and unions

```
specialization Customer (total, exclusive) -> "Natural Person", "Legal Person";
specialization of Employee (partial, overlapping) label d -> Driver, Mechanic;
union (partial, exclusive) -> Person, Company;
```

The form is `specialization|union [of] [GENERAL] (total|partial, exclusive|overlapping) [label TEXT] [clauses] -> CHILD, ...;`

`disjoint` is a synonym of `exclusive`, and `shared` of `overlapping`.

### Loose attributes

`attribute NAME ...;` declares an attribute that belongs to no entity. The editor allows this too.

## Logical model

```
model logical "Store"

table Customer {
  Id: INT pk;
  Name: VARCHAR(80) complement "NOT NULL";
  TaxId: CHAR(11) unique;
}

table Order {
  Number: INT pk;
  Date: DATE;
  Customer: INT fk;
  fk (Customer) -> Customer (Id) on delete "CASCADE" on update "NO ACTION";
}

table Item {
  Order: INT;
  Product: INT;
  separator;
  Quantity: INT;
  pk (Order, Product) name "pk_item";
  fk (Order) -> Order cardinality (1,n) (1,1);
  fk (Product) -> Product (Id) no link;
}

link Customer -- Item cardinality (0,n) (1,1);   // line without a foreign key
```

### Fields

The form is `NAME [: TYPE] [pk] [fk] [unique] [complement TEXT] [clauses];`

- `pk`, `fk` and `unique` are the field flags, as in the editor.
- `complement` is the free text that goes after the type in the generated SQL (`NOT NULL`, `DEFAULT 0`, `AUTO_INCREMENT`…).
- `separator;` is the divider line between fields.
- A field can be referenced by name or by position: `#0` is the first one.

### Constraints

- `pk (FIELDS) [name TEXT];`
- `unique (FIELDS) [name TEXT];`
- `fk (FIELDS) [-> TABLE [(FIELDS)]] [on delete TEXT] [on update TEXT] [name TEXT] [cardinality (c) (c) | no link];`
  - Without a target field list, the referenced table's primary key is used.
  - Each foreign key gets a line in the diagram. `cardinality` sets that line's labels: first this table's side, then the referenced table's side. The default is the editor's, `(0,n) (1,1)`. `no link` creates the constraint without drawing the line.
- `no constraints;` states that the table has no constraint at all, even if some fields are flagged.
- `explicit constraints;` states that only the written constraint lines count, with nothing derived from the flags. `print` writes it when the diagram has a `pk` or `unique` flag without the matching constraint, which is rare.

Constraints are **derived from the flags** when no line covers them: a `pk` over the fields flagged `pk` when there is no `pk (...)` line, and a `unique` constraint for each `unique` field that no `unique (...)` line includes. Written lines are taken as they are, and the fields they mention get the matching flag. So `Number: INT pk;` next to an `fk (...)` line keeps the primary key.

### Free links

`link TABLE -- TABLE [cardinality (c) (c)];` draws a line between two tables with no foreign key behind it.

## Accessories (both model kinds)

```
text "Review with the customer" title "To do";
legend "Colours" {
  "Important" color "#CC0033";
  "Optional" color "#0099997F";   // #RRGGBB or #RRGGBBAA
  "No colour";
}
```

## Errors

`parse` keeps going after an error. It skips to the next `;` or `}` and resumes at the next declaration, so a text with several problems shows all of them at once. Each error has a line, a column (both counted from 1, in characters) and a message in the interface language:

```
line 3, column 8: expected ';' after the attribute, found "Other"
line 6, column 21: invalid cardinality (2,1): use (0,1), (1,1), (0,n) or (1,n)
line 8, column 1: block without a closing '}'
```

Meaning errors (an undeclared name, a missing field, mixed model kinds) are reported at the position of the name involved. They are only reported when the text has no syntax error.

## Canonical form

`print` always writes:

1. the header;
2. for a conceptual model: entities and associative entities, relationships, specializations and unions, loose attributes and accessories, in that order and in diagram order;
3. for a logical model: tables, free links and accessories;
4. names without quotes when they are a single word and not a keyword;
5. constraints as flags when they are exactly the ones derived from the flags, and line by line otherwise (with `explicit constraints;` when reading would derive something extra);
6. every foreign key target with its field list, even when it is the primary key.

So `print(parse(print(d)))` equals `print(d)` for every conceptual or logical diagram. The tests check this on every brModelo 3 sample file and on the logical models converted from them.

## Applying to an existing diagram

`apply(text, diagram)` rebuilds the model from the text and matches each element with an existing one by kind and name. Attributes match by path (`Entity.Composite.Attribute`), and repeated names match in order of appearance. Matched elements keep their id, position, size, style, direction and line geometry. The others are new and get an automatic position:

- new elements go below the existing ones;
- relationships go between the entities they connect;
- specializations go below their general entity;
- attributes go next to their owner.

## Mermaid `erDiagram`

Cardinal also reads Mermaid's `erDiagram` (`parse_mermaid`, `apply_mermaid`). The text is rewritten into this format and then follows the same path, and `mermaid_to_dsl` shows the intermediate result.

```
erDiagram
    CUSTOMER ||--o{ ORDER : places
    ORDER }o--|{ PRODUCT : "contains"
    CUSTOMER {
        int id PK "dictionary entry"
        string name
    }
```

- Crow's-foot marks become the Heuser cardinalities of the same side: `||` (1,1), `|o`/`o|` (0,1), `}o`/`o{` (0,n), `}|`/`|{` (1,n). The spelled-out forms (`only one to zero or more`) work too.
- `PK` marks the identifier, and a trailing `"text"` goes to the data dictionary.
- **Logical model.** If any attribute has `FK`, the text describes tables and becomes a logical model. Each relation gets a foreign key in the table on the "many" side, made of the `FK` fields whose name recalls the referenced table or its key. Without such a field, it becomes a free link.
- **Conceptual model.** Without `FK`, the text becomes a conceptual model, and relations become binary relationships.
- Aliases (`p["Natural Person"]`), `title:` in the `---` front matter, `direction` and `%%` comments are accepted.
- **Round trip.** Most of what Cardinal writes on export comes back on read:
  - accented names, which are kept in the comment;
  - `multivalued (1,n)` and `optional`;
  - composite attributes (`Address.Street`);
  - specializations and unions (`"specialization (total, exclusive)"`);
  - relationships drawn as a box, with attributes or with a higher degree, and their roles.

  Only the label of a specialization is lost.
