CREATE TABLE `chat_message` (
	`timestamp` datetime PRIMARY KEY DEFAULT CURRENT_TIMESTAMP NOT NULL,
	`owner_id` text NOT NULL,
	`chat_user_id` text NOT NULL,
	`content` text NOT NULL
);
--> statement-breakpoint
CREATE TABLE `friend` (
	`id` text PRIMARY KEY NOT NULL,
	`owner_id` text NOT NULL,
	`name` text NOT NULL,
	`avatar` blob,
	`bio` text NOT NULL
);
--> statement-breakpoint
CREATE TABLE `user` (
	`id` text PRIMARY KEY NOT NULL,
	`key` blob NOT NULL,
	`name` text NOT NULL,
	`avatar` blob,
	`bio` text DEFAULT '还没有自我介绍' NOT NULL
);
--> statement-breakpoint
CREATE UNIQUE INDEX `user_name_key` ON `user` (`name`);