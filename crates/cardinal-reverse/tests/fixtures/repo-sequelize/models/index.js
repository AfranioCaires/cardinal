const { Sequelize, DataTypes, Model } = require("sequelize");

const Team = sequelize.define("Team", {
  name: { type: DataTypes.STRING(60), allowNull: false, unique: true },
}, { tableName: "teams" });

class Player extends Model {}
Player.init(
  {
    nickname: DataTypes.STRING,
    teamId: {
      type: DataTypes.INTEGER,
      field: "team_id",
      references: { model: "Team", key: "id" },
      onDelete: "set null",
    },
  },
  { sequelize },
);
