import { pgTable, serial, text, integer, varchar, unique, primaryKey } from "drizzle-orm/pg-core";

export const users = pgTable("users", {
  id: serial("id").primaryKey(),
  fullName: varchar("full_name", { length: 80 }).notNull(),
});

export const posts = pgTable(
  "posts",
  {
    id: serial().primaryKey(),
    authorId: integer("author_id")
      .notNull()
      .references(() => users.id, { onDelete: "cascade" }),
    slug: text("slug").notNull().unique(),
  },
  (table) => ({ byAuthor: unique("by_author").on(table.authorId, table.slug) }),
);

export const follows = pgTable(
  "follows",
  { follower: integer("follower").references(() => users.id), followed: integer("followed") },
  (t) => [primaryKey({ columns: [t.follower, t.followed] })],
);
