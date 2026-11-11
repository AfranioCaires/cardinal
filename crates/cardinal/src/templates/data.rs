use cardinal_core::Diagram;
use cardinal_i18n::tr;

/// Parses starter `text`, which is fixed and known to be valid.
fn parse(text: &str) -> Diagram {
    cardinal_interop::dsl::parse(text)
        .unwrap_or_else(|e| panic!("starter text does not parse: {e:?}\n{text}"))
        .diagram
}

/// Customers placing orders for products: three entities, two relationships and their attributes.
pub fn conceptual() -> Diagram {
    let text = format!(
        "model conceptual \"{name}\"\n\
         entity \"{customer}\" {{ *\"{code}\"; \"{cname}\"; \"{email}\"; }}\n\
         entity \"{order}\" {{ *\"{number}\"; \"{date}\"; }}\n\
         entity \"{product}\" {{ *\"{code}\"; \"{description}\"; \"{price}\"; }}\n\
         relationship \"{places}\" (\"{customer}\" (1,1), \"{order}\" (0,n));\n\
         relationship \"{contains}\" (\"{order}\" (0,n), \"{product}\" (0,n)) {{ \"{quantity}\"; }}\n",
        name = tr!("templates.conceptual.name"),
        customer = tr!("templates.data.customer"),
        order = tr!("templates.data.order"),
        product = tr!("templates.data.product"),
        code = tr!("templates.data.code"),
        cname = tr!("templates.data.customer_name"),
        email = tr!("templates.data.email"),
        number = tr!("templates.data.number"),
        date = tr!("templates.data.date"),
        description = tr!("templates.data.description"),
        price = tr!("templates.data.price"),
        places = tr!("templates.data.places"),
        contains = tr!("templates.data.contains"),
        quantity = tr!("templates.data.quantity"),
    );
    let mut d = parse(&text);
    cardinal_layout::layout_conceptual(&mut d, &cardinal_layout::LayoutOptions::default());
    d
}

/// The same store as tables with keys, ready to generate SQL.
pub fn logical() -> Diagram {
    let text = format!(
        "model logical \"{name}\"\n\
         table \"{customer}\" {{ id: INT pk; \"{cname}\": VARCHAR(80) complement \"NOT NULL\"; email: VARCHAR(120) unique; }}\n\
         table \"{order}\" {{ id: INT pk; \"{date}\": DATE; \"{customer_id}\": INT fk; fk (\"{customer_id}\") -> \"{customer}\" (id); }}\n\
         table \"{product}\" {{ id: INT pk; \"{description}\": VARCHAR(120); \"{price}\": DECIMAL(10,2); }}\n\
         table \"{item}\" {{ \"{order_id}\": INT; \"{product_id}\": INT; \"{quantity}\": INT; \
         pk (\"{order_id}\", \"{product_id}\"); \
         fk (\"{order_id}\") -> \"{order}\"; fk (\"{product_id}\") -> \"{product}\"; }}\n",
        name = tr!("templates.logical.name"),
        customer = tr!("templates.logical.customer"),
        order = tr!("templates.logical.order"),
        product = tr!("templates.logical.product"),
        item = tr!("templates.logical.item"),
        customer_id = tr!("templates.logical.customer_id"),
        order_id = tr!("templates.logical.order_id"),
        product_id = tr!("templates.logical.product_id"),
        cname = tr!("templates.logical.customer_name"),
        date = tr!("templates.logical.date"),
        description = tr!("templates.logical.description"),
        price = tr!("templates.logical.price"),
        quantity = tr!("templates.logical.quantity"),
    );
    let mut d = parse(&text);
    cardinal_layout::layout_logical(&mut d, &cardinal_layout::LayoutOptions::default());
    d
}

/// The same store as a document database: customers with an embedded address, orders that reference their
/// customer and hold their items, products, and reviews of products by customers, read from sample documents.
pub fn document() -> Diagram {
    let text = format!(
        r#"{{
  "{customers}": [{{"_id": {{"$oid": "65a1f0c2e4b0a1b2c3d4e5f6"}}, "{name}": "", "email": "",
    "{address}": {{"{street}": "", "{city}": ""}}}}],
  "{orders}": [{{"_id": {{"$oid": "65a1f0c2e4b0a1b2c3d4e5f7"}}, "{customer_id}": {{"$oid": "65a1f0c2e4b0a1b2c3d4e5f6"}},
    "{placed}": {{"$date": "2024-01-02T10:00:00Z"}},
    "{items}": [{{"{product_id}": {{"$oid": "65a1f0c2e4b0a1b2c3d4e5f8"}}, "{quantity}": 1, "{price}": 9.5}}],
    "total": 9.5}}],
  "{products}": [{{"_id": {{"$oid": "65a1f0c2e4b0a1b2c3d4e5f8"}}, "{description}": "", "{price}": 9.5, "tags": [""]}}],
  "{reviews}": [{{"_id": {{"$oid": "65a1f0c2e4b0a1b2c3d4e5f9"}}, "{product_id}": {{"$oid": "65a1f0c2e4b0a1b2c3d4e5f8"}},
    "{customer_id}": {{"$oid": "65a1f0c2e4b0a1b2c3d4e5f6"}}, "{rating}": 5, "{comment}": ""}}]
}}"#,
        reviews = tr!("templates.document.reviews"),
        rating = tr!("templates.document.rating"),
        comment = tr!("templates.document.comment"),
        customers = tr!("templates.document.customers"),
        orders = tr!("templates.document.orders"),
        products = tr!("templates.document.products"),
        name = tr!("templates.document.customer_name"),
        address = tr!("templates.document.address"),
        street = tr!("templates.document.street"),
        city = tr!("templates.document.city"),
        customer_id = tr!("templates.document.customer_id"),
        placed = tr!("templates.document.placed"),
        items = tr!("templates.document.items"),
        product_id = tr!("templates.document.product_id"),
        quantity = tr!("templates.document.quantity"),
        price = tr!("templates.document.price"),
        description = tr!("templates.document.description"),
    );
    let mut d = cardinal_interop::nosql::diagram_from_json(&text, tr!("templates.document.name"))
        .unwrap_or_else(|e| {
            panic!(
                "starter documents do not parse: {e}
{text}"
            )
        });
    cardinal_layout::arrange(&mut d, &cardinal_layout::LayoutOptions::default());
    d
}
