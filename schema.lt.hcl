schema "main" {}

table "accounts" {
  schema = schema.main

  column "id" {
    type           = integer
    null           = false
    auto_increment = true
  }
  column "name" {
    type = text
    null = false
  }
  column "user_name" {
    type = text
    null = false
  }
  column "avatar" {
    type = blob
    null = true
  }

  primary_key {
    columns = [column.id]
  }
  index "accounts_name_unique" {
    unique  = true
    columns = [column.name]
  }
}
