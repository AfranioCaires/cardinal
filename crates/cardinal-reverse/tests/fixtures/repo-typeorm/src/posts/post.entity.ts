import { Entity, PrimaryGeneratedColumn, ManyToOne, ManyToMany, JoinTable } from "typeorm";
// @Entity() class Commented {}

@Entity()
export class Post {
  @PrimaryGeneratedColumn()
  id: number;

  @ManyToOne(() => User, (user) => user.posts, { nullable: false, onDelete: "CASCADE" })
  author: User;

  @ManyToMany(() => Label)
  @JoinTable({ name: "post_labels" })
  labels: Label[];
}

@Entity()
export class Label {
  @PrimaryColumn()
  name: string;
}
