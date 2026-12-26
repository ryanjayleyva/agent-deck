-- Kept so a Rex config that loads this repo as `require("rex-agent-launcher")`
-- keeps working. The Rex integration is integrations/rex.lua.
return require((...) .. ".integrations.rex")
