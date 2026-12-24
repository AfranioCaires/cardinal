import { Column, Entity, PrimaryGeneratedColumn, CreateDateColumn } from "typeorm";

export abstract class Base {
  @PrimaryGeneratedColumn("uuid")
  id: string;
}

@Entity("users")
export class User extends Base {
  @Column({ type: "varchar", length: 80, unique: true })
  email: string;

  @Column({ nullable: true })
  age?: number;

  @OneToMany(() => Post, (post) => post.author)
  posts: Post[];

  greet(): string {
    return "@Column()";
  }
}
