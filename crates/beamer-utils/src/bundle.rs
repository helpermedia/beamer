//! The names of a plugin's bundles, by what its `Config.toml` says.

/// The file name of a plugin's bundles without the extension: the plugin's
/// name, with a `-` for each run of characters that a file name cannot have
/// on every system. Spaces and dots at the ends go, as Windows drops them.
///
/// An error when nothing is left.
pub fn file_name(name: &str) -> Result<String, String> {
    let mut file_name = String::with_capacity(name.len());
    let mut replacing = false;
    for c in name.chars() {
        let refused = c.is_control() || matches!(c, '/' | '\\' | ':' | '<' | '>' | '"' | '|' | '?' | '*');
        if !refused {
            file_name.push(c);
        } else if !replacing {
            file_name.push('-');
        }
        replacing = refused;
    }
    let file_name = file_name.trim_matches(|c: char| c.is_whitespace() || c == '.' || c == '-');
    if file_name.is_empty() {
        return Err(format!("the name \"{name}\" leaves no file name for the plugin's bundles"));
    }
    Ok(file_name.to_string())
}

/// The bundle identifier of a plugin, the base of those of its formats:
/// `chosen` when the plugin sets one, else `com.<vendor>.<package>`.
///
/// The vendor is taken in lowercase, only its ASCII letters and digits:
/// "My Company" gives `com.mycompany.my-gain`.
pub fn bundle_id(chosen: Option<&str>, vendor: Option<&str>, package: &str) -> Result<String, String> {
    if let Some(chosen) = chosen {
        return if is_bundle_id(chosen) {
            Ok(chosen.to_string())
        } else {
            Err(format!(
                "bundle_id \"{chosen}\" is no bundle identifier: it needs two or more parts with a dot between them, each of ASCII letters, digits and hyphens, such as \"com.mycompany.my-gain\""
            ))
        };
    }

    let vendor: String =
        vendor.unwrap_or_default().chars().filter(char::is_ascii_alphanumeric).map(|c| c.to_ascii_lowercase()).collect();
    if vendor.is_empty() {
        return Err(
            "the plugin needs a vendor with a letter or a digit in it, or a bundle_id such as \"com.mycompany.my-gain\": they name its bundles for the system"
                .to_string(),
        );
    }
    // A package name can have an underscore, an identifier cannot.
    let id = format!("com.{vendor}.{}", package.replace('_', "-"));
    if is_bundle_id(&id) {
        Ok(id)
    } else {
        Err(format!("the package name \"{package}\" does not fit in a bundle identifier: set a bundle_id"))
    }
}

/// Whether `id` can be a bundle identifier.
fn is_bundle_id(id: &str) -> bool {
    let is_part = |part: &str| !part.is_empty() && part.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    id.contains('.') && id.split('.').all(is_part)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_file_name_is_the_name_of_the_plugin() {
        for name in ["Drum Mapper Pro", "EQ-1.5", "Écho & Co, Ltd"] {
            assert_eq!(file_name(name).as_deref(), Ok(name));
        }
    }

    #[test]
    fn test_file_name_has_no_character_a_system_refuses() {
        assert_eq!(file_name("Dry/Wet").as_deref(), Ok("Dry-Wet"));
        assert_eq!(file_name("../../Gain").as_deref(), Ok("Gain"));
        assert_eq!(file_name("A:\\\\B?").as_deref(), Ok("A-B"));
        assert_eq!(file_name(" Gain. ").as_deref(), Ok("Gain"));
        for name in ["", " ", "..", "/", "???"] {
            assert!(file_name(name).is_err(), "\"{name}\"");
        }
    }

    #[test]
    fn test_bundle_id_from_the_vendor_and_the_package() {
        assert_eq!(bundle_id(None, Some("Beamer"), "gain").as_deref(), Ok("com.beamer.gain"));
        assert_eq!(bundle_id(None, Some("My Company, Inc."), "my_gain").as_deref(), Ok("com.mycompanyinc.my-gain"));
        for vendor in [None, Some(""), Some("株式会社")] {
            assert!(bundle_id(None, vendor, "gain").unwrap_err().contains("bundle_id"));
        }
    }

    #[test]
    fn test_a_chosen_bundle_id_wins() {
        let chosen = "io.my-company.Gain2";
        assert_eq!(bundle_id(Some(chosen), Some("Beamer"), "gain").as_deref(), Ok(chosen));
        for refused in ["", "gain", "com..gain", ".com.gain", "com.gain.", "com.my company.gain", "com.my_gain", "com.gain\""] {
            assert!(bundle_id(Some(refused), Some("Beamer"), "gain").is_err(), "\"{refused}\"");
        }
    }
}
