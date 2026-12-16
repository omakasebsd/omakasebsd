-- The Try OmakaseBSD VM shares its clipboard with the Mac: try-clipboard
-- (try/clipboard.c) runs for as long as the desktop does. try/setup.sh
-- installs this in the user's ~/.local/state/omarchy/toggles/hypr, whose
-- files Omarchy's Hyprland configuration loads at every start and reload;
-- the start event comes once, and try-clipboard runs only once a session.

hl.on("hyprland.start", function()
  hl.exec_cmd("/usr/local/libexec/try-clipboard-start")
end)
