-- Create "accounts" table
CREATE TABLE `accounts` (
  `id` integer NOT NULL PRIMARY KEY AUTOINCREMENT,
  `name` text NOT NULL,
  `user_name` text NOT NULL,
  `avatar` blob NULL
);
-- Create index "accounts_name_unique" to table: "accounts"
CREATE UNIQUE INDEX `accounts_name_unique` ON `accounts` (`name`);
