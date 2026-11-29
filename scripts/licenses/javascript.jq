# Reduces license-checker-rseidelsohn's JSON to the same groups as rust.jq.
[
    .[]
    | {
        license: (.licenses | if type == "array" then join(" OR ") else . end),
        text: (.licenseText // ""),
        package: {
            name,
            version,
            source: (
                if (.repository // "") == "" then "https://www.npmjs.com/package/\(.name)"
                # git:// and ssh repository URLs cannot be opened in a browser; serve their https form.
                else .repository | sub("^(git\\+)?(git|ssh)://(git@)?"; "https://") end
            ),
        },
    }
]
| group_by([.license, .text])
| map({license: .[0].license, text: .[0].text, packages: (map(.package) | sort_by(.name, .version))})
| sort_by(.license, .packages[0].name)
