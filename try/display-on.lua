-- The Try OmakaseBSD VM never turns its display off.
--
-- Omarchy's lock screen turns the display off through Hyprland's DPMS
-- five seconds after the last input, and Omarchy locks after five idle
-- minutes. In the VM the display is the app's window: the Mac puts the
-- display to sleep itself, and a guest that turns it off leaves an almost
-- black window that looks like a hung VM until the pointer moves.
--
-- Every DPMS request goes through hl.dsp.dpms; here a request to turn a
-- display off turns it on instead, and the rest pass unchanged. Locking
-- stays as Omarchy has it. try/setup.sh installs this in the user's
-- ~/.local/state/omarchy/toggles/hypr, whose files Omarchy's Hyprland
-- configuration loads at every start and reload.

local dpms = rawget(_G, "try_dpms") or hl.dsp.dpms
_G.try_dpms = dpms

hl.dsp.dpms = function(args)
  if type(args) == "table" and (args.action == "disable" or args.action == "toggle") then
    args = { action = "enable", monitor = args.monitor }
  end
  return dpms(args)
end
