---------------------------- MODULE Installer ----------------------------
EXTENDS Naturals, FiniteSets, TLC

CONSTANTS Legacy, YubiKeyAvailable,
          UserSecret, RootSecret, DiskSecret, WifiSecret

Secrets == {UserSecret, RootSecret, DiskSecret, WifiSecret}

RootKey == "Password for root account"
UserKey == "Password for user"
NewPassphraseKey == "New passphrase"
DataPassphraseKey == "Passphrase for the data volume"
SshKey == "Public ssh key for user"
WifiKey == "WPA passphrase"
SshdKey == "Start sshd(8) by default"
SshPublicKey == "ssh-ed25519 AAAA"

DiskPassphraseKey(u) ==
  IF u = "ssh" THEN DataPassphraseKey ELSE NewPassphraseKey

RequiredKeys(unlock, hasSshKey, wifiMode) ==
  {UserKey, RootKey, SshdKey}
  \cup (IF unlock = "yubikey" THEN {} ELSE {DiskPassphraseKey(unlock)})
  \cup (IF hasSshKey THEN {SshKey} ELSE {})
  \cup (IF wifiMode = "wpa" THEN {WifiKey} ELSE {})

RequiredSecretRoles(unlock, wifiMode) ==
  {"user", "root"}
  \cup (IF unlock = "yubikey" THEN {} ELSE {"disk"})
  \cup (IF wifiMode = "wpa" THEN {"wifi"} ELSE {})

UnlockOptions(p) ==
  IF p = "desktop"
  THEN (IF YubiKeyAvailable THEN {"console", "yubikey"} ELSE {"console"})
  ELSE (IF YubiKeyAvailable
        THEN {"console", "ssh", "yubikey"}
        ELSE {"console", "ssh"})

VARIABLES phase, profile, unlock, wifiMode, hasSshKey,
          userPassword, rootPassword, diskPassphrase, wifiKey,
          askedRoles, respFile, log, respLog, mail, installed

vars == <<phase, profile, unlock, wifiMode, hasSshKey,
          userPassword, rootPassword, diskPassphrase, wifiKey,
          askedRoles, respFile, log, respLog, mail, installed>>

EmptyRespFile == [k \in {} |-> ""]
SshdValue == IF profile = "server" THEN "yes" ELSE "no"
NonSecretAnswers == {"UTC", SshdValue}

RespValue(k) ==
  CASE k = RootKey -> rootPassword
    [] k = UserKey -> userPassword
    [] k = DiskPassphraseKey(unlock) -> diskPassphrase
    [] k = SshKey -> SshPublicKey
    [] k = WifiKey -> wifiKey
    [] k = SshdKey -> SshdValue
    [] OTHER -> "unexpected"

SecretValuesIn(f) == {f[k] : k \in DOMAIN f} \cap Secrets

Init ==
  /\ phase = "Init"
  /\ profile = "none"
  /\ unlock = "none"
  /\ wifiMode = "none"
  /\ hasSshKey = FALSE
  /\ userPassword = "none"
  /\ rootPassword = "none"
  /\ diskPassphrase = "none"
  /\ wifiKey = "none"
  /\ askedRoles = {}
  /\ respFile = EmptyRespFile
  /\ log = {}
  /\ respLog = {}
  /\ mail = {}
  /\ installed = {}

ChooseProfile ==
  /\ phase = "Init"
  /\ profile' \in {"desktop", "server"}
  /\ phase' = "Network"
  /\ UNCHANGED <<unlock, wifiMode, hasSshKey, userPassword, rootPassword,
                  diskPassphrase, wifiKey, askedRoles, respFile, log, respLog,
                  mail, installed>>

ChooseNetwork ==
  /\ phase = "Network"
  /\ \E w \in {"none", "open", "wpa"} :
       /\ wifiMode' = w
       /\ wifiKey' = IF w = "wpa" THEN WifiSecret ELSE "none"
       /\ askedRoles' = IF w = "wpa"
                        THEN askedRoles \cup {"wifi"}
                        ELSE askedRoles
  /\ phase' = "SshKey"
  /\ UNCHANGED <<profile, unlock, hasSshKey, userPassword, rootPassword,
                  diskPassphrase, respFile, log, respLog, mail, installed>>

ChooseSshKey ==
  /\ phase = "SshKey"
  /\ hasSshKey' \in {TRUE, FALSE}
  /\ phase' = "Unlock"
  /\ UNCHANGED <<profile, unlock, wifiMode, userPassword, rootPassword,
                  diskPassphrase, wifiKey, askedRoles, respFile, log, respLog,
                  mail, installed>>

ChooseUnlock ==
  /\ phase = "Unlock"
  /\ unlock' \in UnlockOptions(profile)
  /\ phase' = "UserPassword"
  /\ UNCHANGED <<profile, wifiMode, hasSshKey, userPassword, rootPassword,
                  diskPassphrase, wifiKey, askedRoles, respFile, log, respLog,
                  mail, installed>>

AskUserPassword ==
  /\ phase = "UserPassword"
  /\ userPassword' = UserSecret
  /\ askedRoles' = askedRoles \cup {"user"}
  /\ phase' = "RootPassword"
  /\ UNCHANGED <<profile, unlock, wifiMode, hasSshKey, rootPassword,
                  diskPassphrase, wifiKey, respFile, log, respLog, mail,
                  installed>>

AskRootPassword ==
  /\ phase = "RootPassword"
  /\ IF Legacy
     THEN (rootPassword' = userPassword /\ askedRoles' = askedRoles)
     ELSE (rootPassword' = RootSecret /\ askedRoles' = askedRoles \cup {"root"})
  /\ phase' = "DiskPassphrase"
  /\ UNCHANGED <<profile, unlock, wifiMode, hasSshKey, userPassword,
                  diskPassphrase, wifiKey, respFile, log, respLog, mail,
                  installed>>

AskDiskPassphrase ==
  /\ phase = "DiskPassphrase"
  /\ IF unlock = "yubikey"
     THEN (diskPassphrase' = "none" /\ askedRoles' = askedRoles)
     ELSE IF Legacy
          THEN (diskPassphrase' = userPassword /\ askedRoles' = askedRoles)
          ELSE (diskPassphrase' = DiskSecret
                /\ askedRoles' = askedRoles \cup {"disk"})
  /\ phase' = "WriteResp"
  /\ UNCHANGED <<profile, unlock, wifiMode, hasSshKey, userPassword,
                  rootPassword, wifiKey, respFile, log, respLog, mail,
                  installed>>

WriteResponseFile ==
  /\ phase = "WriteResp"
  /\ respFile' =
       [k \in RequiredKeys(unlock, hasSshKey, wifiMode) |-> RespValue(k)]
  /\ phase' = "AutoInstall"
  /\ UNCHANGED <<profile, unlock, wifiMode, hasSshKey, userPassword,
                  rootPassword, diskPassphrase, wifiKey, askedRoles, log,
                  respLog, mail, installed>>

AutoInstall ==
  /\ phase = "AutoInstall"
  /\ log' = log \cup NonSecretAnswers \cup {"<provided>"}
  /\ respLog' = respLog \cup NonSecretAnswers
                  \cup (IF Legacy THEN SecretValuesIn(respFile) ELSE {})
  /\ phase' = "FinishUp"
  /\ UNCHANGED <<profile, unlock, wifiMode, hasSshKey, userPassword,
                  rootPassword, diskPassphrase, wifiKey, askedRoles, respFile,
                  mail, installed>>

FinishUp ==
  /\ phase = "FinishUp"
  /\ IF Legacy
     THEN (installed' = installed \cup (respLog \cap Secrets)
           /\ respLog' = respLog)
     ELSE (installed' = installed /\ respLog' = {})
  /\ respFile' = EmptyRespFile
  /\ phase' = "Mail"
  /\ UNCHANGED <<profile, unlock, wifiMode, hasSshKey, userPassword,
                  rootPassword, diskPassphrase, wifiKey, askedRoles, log, mail>>

MailLog ==
  /\ phase = "Mail"
  /\ mail' = mail \cup log \cup (IF Legacy THEN respLog ELSE {})
  /\ respLog' = {}
  /\ phase' = "Done"
  /\ UNCHANGED <<profile, unlock, wifiMode, hasSshKey, userPassword,
                  rootPassword, diskPassphrase, wifiKey, askedRoles, respFile,
                  log, installed>>

Done ==
  /\ phase = "Done"
  /\ UNCHANGED vars

Next ==
  ChooseProfile \/ ChooseNetwork \/ ChooseSshKey \/ ChooseUnlock \/
  AskUserPassword \/ AskRootPassword \/ AskDiskPassphrase \/
  WriteResponseFile \/ AutoInstall \/ FinishUp \/ MailLog \/ Done

Spec == Init /\ [][Next]_vars

RequiredSecretsAsked ==
  phase \in {"WriteResp", "AutoInstall", "FinishUp", "Mail", "Done"} =>
    askedRoles = RequiredSecretRoles(unlock, wifiMode)

CurrentSecretValues ==
  {userPassword, rootPassword}
  \cup (IF unlock = "yubikey" THEN {} ELSE {diskPassphrase})
  \cup (IF wifiMode = "wpa" THEN {wifiKey} ELSE {})

DistinctSecretValues ==
  phase \in {"WriteResp", "AutoInstall", "FinishUp", "Mail", "Done"} =>
    Cardinality(CurrentSecretValues)
      = Cardinality(RequiredSecretRoles(unlock, wifiMode))

RespFileMatchesAnswers ==
  phase = "AutoInstall" =>
    /\ DOMAIN respFile = RequiredKeys(unlock, hasSshKey, wifiMode)
    /\ \A k \in DOMAIN respFile : respFile[k] = RespValue(k)

NoSecretInLog == log \cap Secrets = {}
NoSecretInAnswerLog == respLog \cap Secrets = {}
NoSecretInMail == mail \cap Secrets = {}
NoPlaintextSecretInstalled == installed \cap Secrets = {}

DoneCleansUp ==
  phase = "Done" =>
    /\ respFile = EmptyRespFile
    /\ respLog = {}
    /\ installed \cap Secrets = {}

Invariants ==
  /\ RequiredSecretsAsked
  /\ DistinctSecretValues
  /\ RespFileMatchesAnswers
  /\ NoSecretInLog
  /\ NoSecretInAnswerLog
  /\ NoSecretInMail
  /\ NoPlaintextSecretInstalled
  /\ DoneCleansUp

=============================================================================
