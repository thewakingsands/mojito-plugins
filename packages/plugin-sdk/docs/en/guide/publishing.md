# Publishing and updates

Once you've packaged the `.lgpkg` file, the next step is to let users install it and receive updates when you publish a new version. This chapter covers LookingGrass plugin repositories, and uses GitHub as an example to walk through publishing the first version and publishing an update.

If you haven't packaged your plugin yet, read [Packaging and signing](./packaging.md) first.

## Plugin repositories

LookingGrass plugins are distributed through **plugin repositories**. Besides the official repository built into LookingGrass, anyone can put their own plugin repository online. After a user adds the repository's address in LookingGrass, they can browse and install the plugins in it.

A plugin repository needs only two things:

- the packaged `.lgpkg` files;
- a `catalog.json` file that describes those plugins.

`catalog.json` is your plugin repository. It lists each plugin in the repository, its current version, and the download address of its `.lgpkg` file. The "repository address" a user adds is the address of `catalog.json`.

LookingGrass doesn't need a dedicated server program. All it needs is to be able to download these files directly over HTTPS. So you can put them on GitHub Pages, object storage or any static website.

LookingGrass downloads each repository's `catalog.json` again at startup, and when the user clicks “检查更新” (Check for updates) on the “插件” (Plugins) page. After you change `catalog.json`, users see the new content the next time they start LookingGrass or check for updates.

## The structure of catalog.json

This catalog points to the signed package `first.lgpkg` in the [example repository](https://github.com/thewakingsands/mojito-plugins/tree/main/examples/catalog). Download the package and run `verify` to check its metadata. For your own plugin, use the verification output and download URL for your own package.

```json
{
  "schemaVersion": 1,
  "releases": [
    {
      "pluginId": "example.static-catalog",
      "version": "1.0.0",
      "apiVersion": "^1.0.0",
      "downloadUrl": "https://raw.githubusercontent.com/thewakingsands/mojito-plugins/50ace3da38766ab67cec798df8c50a5d20eed3c7/examples/catalog/first.lgpkg",
      "size": 1110,
      "sha256": "9981c2e900406807b3542f367984634eaf6de7287c548dece50023bc76875fc2",
      "manifest": {
        "apiVersion": "^1.0.0",
        "capabilities": [],
        "category": "feature",
        "entry": {
          "kind": "worker",
          "path": "entry.mjs"
        },
        "id": "example.static-catalog",
        "name": "Static catalog example",
        "networkOrigins": [],
        "schemaVersion": 1,
        "version": "1.0.0"
      },
      "signer": "dc26b548c925bcd40586d5376d57e94c53cc62e7d83d5476d55433992b617361"
    }
  ]
}
```

There are two fields at the top level: `schemaVersion` is always `1`, and `releases` is an array in which each item is called a **release entry** and describes one version of one plugin.

### Release entry fields

| Field | Required | Content |
| --- | --- | --- |
| `pluginId` | Required | The plugin's ID, the same as `id` in `plugin.json`. |
| `version` | Required | The plugin's version, the same as `version` in `plugin.json`. |
| `apiVersion` | Required | The range of Plugin API versions the plugin is compatible with, the same as `apiVersion` in `plugin.json`. |
| `downloadUrl` | Required | The download address of the `.lgpkg` file. It has to be a full HTTP or HTTPS address, not a relative one. |
| `size` | Required | The byte count of the whole `.lgpkg` file. |
| `sha256` | Required | The SHA-256 value of the whole `.lgpkg` file. |
| `manifest` | Required | The signed manifest in the package. Its content has to be exactly the same as the one in the package. |
| `signer` | Required | The signer's fingerprint, made up of 64 lowercase hexadecimal characters. |
| `os`, `arch` | Native plugins only | Native plugins must fill in `"os": "win32"` and `"arch": "x64"`, the same as the entry declaration in the manifest. Plugins whose backend is a Worker can't fill in these two fields. |
| `changelog` | Optional | Release notes. If present, it can't be an empty string. |

Each of these fields has a purpose:

- **`manifest` lets users see the plugin's details before downloading.** When users browse the repository, the name, description, author and requested permissions that LookingGrass shows all come from this `manifest`, because the package hasn't been downloaded yet. So it has to be exactly the same as the manifest in the package. Otherwise, what users see isn't the plugin they're about to install.
- **`size` and `sha256` check that the downloaded file is complete.** After LookingGrass downloads the `.lgpkg` file, it uses them to check that the file is complete and hasn't been swapped.
- **`signer` tells publishers apart.** Different publishers may use the same plugin ID. LookingGrass uses `signer` to tell them apart and to decide whether a version can be an update of an installed plugin.
- **`changelog` is shown to users.** LookingGrass shows it as “更新内容” (What's new) in the plugin details under “浏览仓库” (Browse repositories), and also in the “更新” (Updates) list. Each non-empty line is shown as one item. If a line starts with `-`, `*` or `•`, LookingGrass strips that symbol. For example, `"Fixed inaccurate timing\nAdded an English interface"` is shown as two items.

### How LookingGrass checks catalog.json

LookingGrass reads the catalog before checking individual entries in `releases`. The entire refresh fails if the JSON cannot be parsed, `schemaVersion` is not `1`, or `releases` is not an array. If a cached copy exists, LookingGrass keeps displaying the last successful result.

If an individual entry is invalid, users can still browse and install the other valid plugins. Select “全部” (All) in “浏览仓库” (Browse repositories) to see invalid entries. Correct them and [test locally](#testing-locally).

- List only one version per plugin ID. LookingGrass keeps the first valid entry for each ID and lists subsequent duplicates as invalid.
- Extra fields do not invalidate an entry or replace required fields. The values of `pluginId`, `version`, `apiVersion`, `os` and `arch` must match the entry's `manifest`.
- Set the category in `manifest.category`. During installation, LookingGrass also compares the complete `manifest` with the signed manifest in the package. Even a change to the category alone requires a new package and a catalog update.

## Getting the release entry details

You don't need to write most of the information in a release entry by hand. Both the `pack` and `verify` commands of the packaging tool print it. For a plugin that's already packaged, you can look it up again at any time:

```sh
npx @ffcafe/mojito-package verify ./example.my-plugin-0.1.0.lgpkg
```

Fill the values from the output into the release entry according to this table:

| Field in the output | Goes into the release entry's |
| --- | --- |
| The outermost `size` | `size` |
| The outermost `sha256` | `sha256` |
| `metadata.manifest` | `manifest` (copy the whole object as it is) |
| `signer.fingerprint` | `signer` |

`pluginId`, `version` and `apiVersion` can be copied from the manifest. `downloadUrl` depends on where you upload the file, as described in the next section.

::: warning Don't mix up size and sha256
`metadata.archiveSize` and `metadata.archiveSha256` in the output describe the compressed data inside the package, not the whole file. Use the outermost `size` and `sha256`. If you get them wrong, installation fails for users because the file check fails.
:::

The [plugin package workbench](https://thewakingsands.github.io/mojito-plugins/) also shows this information after packaging or checking. The workbench's “复制 JSON” (Copy JSON) button copies only `size` and `sha256`. The `manifest` is in “签名元数据” (Signature metadata) under “签名与文件” (Signature and files), and `signer` is in “签名者指纹” (Signer fingerprint) in the same place. You have to fill these in separately.

## Publishing the first version

Using GitHub as an example, this section walks through the complete process of publishing a plugin from scratch. Suppose your plugin ID is `example.my-plugin` and your GitHub user name is `example`.

### Step 1: Prepare the repository directory

Create a new public repository on GitHub, for example `my-plugins`, to hold the plugin repository's files. We recommend this directory structure:

```
my-plugins/
├── catalog.json
└── packages/
    └── example.my-plugin-0.1.0.lgpkg
```

Give the `.lgpkg` file of each version a file name that includes the version, and don't delete old files after you publish a new version. That way, each version has a fixed download address, and when you later need to send users back to an old version, you only have to change `catalog.json`.

### Step 2: Choose hosting and decide the addresses

The address of `catalog.json` has to be an HTTPS address, and the addresses of the `.lgpkg` files can be HTTP or HTTPS. Both have to download the file itself directly. On GitHub, there are two ways to do this:

- **GitHub Pages.** Enable GitHub Pages in the repository settings and choose to publish from the default branch. Once enabled, file addresses look like `https://example.github.io/my-plugins/catalog.json`.
- **raw.githubusercontent.com.** No extra setup is needed. File addresses look like `https://raw.githubusercontent.com/example/my-plugins/main/catalog.json`, where `main` is the branch name.

Note that an address on the GitHub website with `/blob/` in the path opens a web page that displays the file, not the file itself, so it can't be used.

With GitHub Pages as the example, the package's download address is:

```
https://example.github.io/my-plugins/packages/example.my-plugin-0.1.0.lgpkg
```

### Step 3: Write catalog.json

Start with the [example catalog](#the-structure-of-catalog-json) and replace `downloadUrl` with the address from step 2. Run `verify` on the package you plan to upload. Follow the [field mapping](#getting-the-release-entry-details) to fill in the details for that package, including the entire `manifest` and the signer fingerprint. Add a `changelog` if you want to include release notes.

### Step 4: Upload and confirm the addresses

Commit and push `catalog.json` and the `packages` directory to GitHub. After GitHub Pages finishes deploying, open the addresses of `catalog.json` and the `.lgpkg` file in a browser and confirm that both download the file directly, instead of showing a 404 page or some other web page.

### Step 5: Add the repository in LookingGrass

Open “设置 › 插件仓库” (Settings › Plugin repositories) in LookingGrass, enter a name and the repository address, which is the address of `catalog.json`, and click “添加仓库” (Add repository). The name can be at most 10 characters and can contain only Chinese characters, English letters and underscores. LookingGrass shows a risk notice, “添加第三方插件仓库” (Add a third-party plugin repository). After you click “继续添加” (Continue adding), the repository is added.

When you add a repository, LookingGrass doesn't download `catalog.json` right away. Open the “插件” page, click “检查更新”, then switch to “浏览仓库”, and you should see your plugin. Install it once to confirm the whole process works. Finally, tell your users the repository address.

## What users see

After a user adds your repository, selecting your plugin under “浏览仓库” on the “插件” page shows:

- the plugin's name, ID, version and description;
- “来源” (Source), which is the name the user entered when adding the repository;
- “作者” (Author), which is `author` in the manifest. If `author` isn't filled in, the first few characters of the signer fingerprint are shown here. Clicking it copies the full signer fingerprint;
- “许可证” (License), which is `license` in the manifest;
- “更新内容” (What's new), which is `changelog` in the release entry;
- the services the plugin depends on, and the permissions it requests.

Users can choose here whether to allow each sensitive permission, then click “安装并启用” (Install and enable). For a detailed explanation of permissions, see [Permissions](./permissions.md).

If the plugin's `apiVersion` isn't compatible with the user's LookingGrass, the plugin shows “需要更新的透镜草版本” (A newer version of LookingGrass is required) and can't be installed.

After LookingGrass downloads the package, it checks the file's size and SHA-256, and whether the manifest and signer in the package match those in `catalog.json`. If they don't, installation fails with the message “插件包与仓库信息不符，请联系仓库维护者。” (The package doesn't match the repository information. Contact the repository maintainer.). What the user sees and confirms before installing is the plugin described in the repository, so LookingGrass doesn't install a package that differs from that description.

### Sending a package directly

During testing, you can also send the `.lgpkg` file directly to someone. They click “从文件安装” (Install from file) on the “插件” page and confirm the “安装本地插件” (Install local plugin) risk notice to install it. A plugin installed this way shows its source as “本地文件” (Local file).

A plugin installed from a file has no corresponding repository. LookingGrass offers it an update only when one of the repositories the user has added contains a higher version published by the same signer.

## Testing locally

Before pushing `catalog.json` online, you can test it locally. LookingGrass allows a local HTTP address as a repository address, for example `http://127.0.0.1:18080/catalog.json`.

Start any static file server in the repository directory, for example:

```sh
python -m http.server 18080 --bind 127.0.0.1
```

Then temporarily change `downloadUrl` to the local address, for example `http://127.0.0.1:18080/packages/example.my-plugin-0.1.0.lgpkg`, and add `http://127.0.0.1:18080/catalog.json` in LookingGrass. Changing the download address doesn't require repackaging, because the signature covers only the package itself.

## Hosting requirements

Whichever hosting you use, it has to meet these requirements:

- The address of `catalog.json` has to be an HTTPS address and can't redirect to HTTP. Only local addresses (`127.0.0.1`, `localhost` and `[::1]`) can use HTTP.
- The addresses of the `.lgpkg` files can use HTTP. After downloading, LookingGrass checks the file against the `size` and `sha256` in `catalog.json`.
- Addresses can't contain a user name or a password.
- Addresses have to download the file itself directly.
- The server has to start responding within 30 seconds. The download itself has no time limit.

The server may return `ETag` or `Last-Modified`, but this isn't required. If it does, LookingGrass sends the matching request headers on its next check, so `catalog.json` doesn't need to be downloaded again when it hasn't changed.

## Publishing an update

Your plugin already has users, and now you want to publish version 0.2.0:

1. Raise `version` in `plugin.json`, keeping the plugin ID the same.
2. Rebuild the plugin and package it with **the same private key**, for example writing `packages/example.my-plugin-0.2.0.lgpkg`.
3. Use `verify` to get the new release entry details.
4. In `catalog.json`, replace this plugin's entry with the new version's information. Each plugin can appear only once, so change the original entry directly instead of adding a new one.
5. Commit and push. Leave the old version's `.lgpkg` file where it is.

If a package you published earlier has no `category`, newer versions of LookingGrass reject its entry. Add `category` to `plugin.json`, raise `version`, sign and package it again, and update the entry from the new package. Editing only the `manifest` in `catalog.json` doesn't help, because it has to match the signed manifest in the package. For users who installed an old version, the plugin list shows it as unreadable (“无法读取”) when the current version or the version they could roll back to lacks the field. If they remove the plugin, its data may be deleted with it.

The next time the user starts LookingGrass or clicks “检查更新”, they see the new version and its release notes under “更新” on the “插件” page. After the user clicks “更新”, LookingGrass downloads and installs the new version. Updates aren't installed automatically, and need the user's confirmation.

Only versions that meet the following conditions are offered to users as updates:

- They are signed with **the same private key** as the installed version.
- They are compatible with the Plugin API version of the user's current LookingGrass.

If the new version requests a new permission, explain why in `changelog`, so users know why the permission is needed.

If you've only changed the download address and the file itself hasn't changed, you don't need to repackage. Just change `downloadUrl`.

### When the new version fails to start

After an update, if the new version fails to start, LookingGrass automatically restores the previously installed version, along with the plugin's configuration from before the update. The user sees the message “新版本启动失败，已恢复到之前的版本。” (The new version failed to start and the previous version has been restored.), and “更新记录” (Update history) in the plugin details also shows “已回滚” (Rolled back).

Users can also click “回滚” (Roll back) in the plugin details to go back to the previously installed version on their own.

### Going back to an old version

If the new version has a serious problem, you can change this plugin's entry in `catalog.json` back to the old version's information, so that users who have already updated go back to the old version.

This works because of LookingGrass's rule for deciding on updates: in the repository the user installed the plugin from, as long as an entry's version differs from the installed version, LookingGrass offers it as an update, even if the version number is lower. So after you change the entry back to 0.1.0, users who have already installed 0.2.0 also see 0.1.0 under “更新” and can "update" to that version.

This is also why we recommend keeping old `.lgpkg` files: as long as the old file can still be downloaded, going back to the old version only requires changing `catalog.json`.

::: tip
A plugin may also appear in other repositories that the user has added. For entries from other repositories, LookingGrass offers only higher versions from the same signer as updates. Going back to an old version only works for the repository the user used to install the plugin.
:::

### Changing the repository address

The repository address a user has added can't be edited. It can only be removed and added again. So keep the address of `catalog.json` unchanged as far as you can. If you really need to change the address, ask users to add the new one. In the new repository, only versions higher than the installed version are offered as updates.

## Private key lost or replaced

Plugin updates have to be signed with the original private key. A version signed with another private key isn't offered to users as an update, even if the plugin ID is the same. Instead, it appears under “浏览仓库” as another publisher's plugin, with a notice that the installed plugin comes from a different publisher.

If the user chooses “更换发布者并安装” (Change publisher and install), LookingGrass asks for confirmation again, then uninstalls the original plugin, deletes all of its data and permission settings, and installs the new package. The deleted data can't be recovered.

So be sure to back up your private key. If the private key is really lost, you can only publish with a new private key and tell users that installing the new version clears the existing data. See [Packaging and signing](./packaging.md#why-the-private-key-matters-so-much) for details.

## Summary

- A plugin repository is just a `catalog.json` and some `.lgpkg` files. `catalog.json` has to be served over HTTPS, and the `.lgpkg` files can also be served over HTTP.
- The `size`, `sha256`, `manifest` and `signer` in a release entry come from the packaging tool's output. Use the outermost `size` and `sha256`.
- Each plugin can appear only once in `catalog.json`. When publishing an update, replace the original entry directly.
- Updates have to be signed with the same private key. Keep the old versions' files, and when needed change the entry back to the old version to send users back to it.
