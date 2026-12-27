-- Remap the legacy 5-bit permission values onto the Discord permission
-- bitfield: VIEW(1)->VIEW_CHANNEL(1024), SEND(2)->SEND_MESSAGES(2048),
-- MANAGE_CHANNELS(4)->16, MANAGE_ROLES(8)->1048576*256=268435456,
-- MANAGE_MEMBERS(16)->KICK_MEMBERS(2)|BAN_MEMBERS(4)|MODERATE_MEMBERS(1<<40).
-- Roles holding exactly the old PERM_ALL (31) also gain ADMINISTRATOR(8).
UPDATE roles SET permissions =
    (CASE WHEN permissions & 1 <> 0 THEN 1024 ELSE 0 END)
  | (CASE WHEN permissions & 2 <> 0 THEN 2048 ELSE 0 END)
  | (CASE WHEN permissions & 4 <> 0 THEN 16 ELSE 0 END)
  | (CASE WHEN permissions & 8 <> 0 THEN 268435456 ELSE 0 END)
  | (CASE WHEN permissions & 16 <> 0 THEN 1099511627778 ELSE 0 END)
  | (CASE WHEN permissions = 31 THEN 8 ELSE 0 END);
