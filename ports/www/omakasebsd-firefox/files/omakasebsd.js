// OmakaseBSD's default preferences for Firefox. They are defaults, not
// locks: a user's own setting in Settings or about:config wins. What the
// OpenBSD package already sets (in browser/defaults/preferences and
// distribution/policies.json) is not repeated here.

// No welcome tour or privacy notice tab on the first start, and no
// "what's new" page after a package update.
pref("browser.aboutwelcome.enabled", false);
pref("datareporting.policy.firstRunURL", "");
pref("browser.startup.homepage_override.mstone", "ignore");

// Send nothing to Mozilla: no health report or other data submission,
// which also removes the notification bar about it, no crash reports
// sent behind the user's back, no ad attribution.
pref("datareporting.healthreport.uploadEnabled", false);
pref("datareporting.policy.dataSubmissionEnabled", false);
pref("browser.crashReports.unsubmittedCheck.autoSubmit2", false);
pref("dom.private-attribution.submission.enabled", false);

// No sponsored suggestions or recommendations in the address bar and the
// add-ons manager.
pref("browser.urlbar.suggest.quicksuggest.sponsored", false);
pref("browser.urlbar.suggest.quicksuggest.nonsponsored", false);
pref("browser.discovery.enabled", false);
pref("extensions.htmlaboutaddons.recommendations.enabled", false);

// HTTPS only: plain HTTP pages ask before they load.
pref("dom.security.https_only_mode", true);
