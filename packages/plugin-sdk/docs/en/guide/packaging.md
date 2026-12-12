# Packaging and signing

While you develop a plugin, LookingGrass loads it straight from your project directory. To give the plugin to other people, though, you need to package it into a single file. The plugin that users install is a `.lgpkg` file. It contains all the built files of the plugin, plus a signature that you generate with your private key.

This chapter covers what the signature is for, and how to package with the plugin package workbench or the command-line tool. After packaging, continue with [Publishing and updates](./publishing.md) to put the plugin online so users can install and update it.

## What the signature is for

Every `.lgpkg` file carries a signature. The signature is generated from your **private key**. Anyone can verify it with the public key included in the package, but only someone holding the private key can generate it. The signature gives users two kinds of protection.

**First, the package hasn't been modified since it was signed.** The signature covers the manifest and every file in the package. If anyone changes a single byte in the package after you package it, the signature becomes invalid and LookingGrass refuses to install the package.

**Second, every update of the plugin comes from the same publisher.** When a user installs your plugin for the first time, LookingGrass records the signer's fingerprint, which is the SHA-256 value of your public key. From then on, only versions signed with the same private key are installed as updates of this plugin. Even if someone publishes a package with the same plugin ID, it isn't treated as an update of this plugin as long as the private key is different. If the user insists on installing it, LookingGrass first deletes all of the original plugin's data, so the new package can't read that data either.

Note that a signature doesn't prove who the publisher is. Anyone can generate a private key and sign a valid plugin package. A signature only says "this package comes from the same private key as the earlier versions". It doesn't say "this package comes from someone trustworthy". Whether users trust you depends on where they got the address of your plugin repository.

### Why the private key matters so much

Because LookingGrass identifies publishers by their private keys, the private key is your only credential as a publisher:

- **Back up your private key.** If you lose it, you can no longer publish updates for this plugin. A version signed with a new private key comes from a different publisher as far as LookingGrass is concerned. If the user chooses to install it, all of the original plugin's data and permission settings are deleted. See [Publishing and updates](./publishing.md#private-key-lost-or-replaced) for details.
- **Protect your private key.** Anyone who gets your private key can publish updates that LookingGrass believes come from you. So don't commit the private key to a git repository, and don't put it in the plugin's build directory.

You only need to generate the private key once, and every later version of the plugin is signed with it.

## Before packaging

Whichever way you package, the thing you package is the plugin's **built directory**, not the source directory. This directory has to meet these requirements:

- There is a `plugin.json` at the root of the directory.
- The entry file that `entry.path` in `plugin.json` points to, and all the files used by the plugin's pages and overlays, are in this directory.
- The directory contains no symbolic links and no file names that would conflict on Windows (for example, two files that differ only in letter case).

If you build with a tool such as Vite, this is usually the `dist` directory the build writes to. For the structure of the directory, see [Plugin structure](./structure.md).

Before packaging, make sure `version` in `plugin.json` has been updated and that `category` is written. Every release of the same plugin should use a new version number. The packaging tool and the workbench check only the package structure and `entry.path`, not manifest rules such as `category`. A directory with a missing or wrong `category` still packages successfully, but LookingGrass rejects the package when it loads or installs it, or validates the catalog. Before packaging, register and start the built directory in the developer tools, or check `plugin.json` with `manifest()` from `@ffcafe/mojito-plugin-sdk/schema`.

## Packaging in the browser

The [plugin package workbench](https://thewakingsands.github.io/mojito-plugins/) is a web page that can generate or import a private key, package a built directory, and check existing `.lgpkg` files. All files and private keys are processed only on your computer and are never uploaded.

The workbench's “打包” (Package) page has three steps.

### Step 1: Signing private key

If you already have a private key, drag the key file onto “签名私钥” (Signing private key), or click “选择文件” (Choose file). The private key file is the JWK of an Ed25519 private key. Private keys generated by the command-line tool can be used here as well.

If this is your first plugin, click “为新插件生成私钥” (Generate a private key for a new plugin). After generating it, the workbench asks you to click “导出私钥” (Export private key) first and save the key to your computer before you can package. This makes sure you have a backup of the private key before you publish.

The private key is kept only in the memory of the current page, so you need to import it again after refreshing or closing the page. A key you've already imported can be exported again.

### Step 2: plugin directory

Build the plugin, then drag the built directory onto “插件目录” (Plugin directory), or click “选择文件夹” (Choose folder).

### Step 3: Sign and package

Choose a compression method. “LZMA2” compresses the files in the package and suits most plugins, while “不压缩” (No compression) stores the files as they are. Then click “签名并打包” (Sign and package).

When packaging finishes, the right side shows the plugin's information and the “发布条目” (Release entry), which contains the `size` and `sha256` of the whole `.lgpkg` file. Click “下载插件包” (Download package) to save the `.lgpkg` file. The file name is made up of the plugin ID and the version, for example `example.my-plugin-0.1.0.lgpkg`. Expand “签名与文件” (Signature and files) to see the signer fingerprint, the list of files in the package and the signature metadata. You'll use all of this information when publishing.

## Packaging on the command line

If you want to package in a build script or in CI, you can use the command-line packaging tool. It uses the same codec as the workbench and produces packages in the same format.

### Preparing the packaging tool

First install [Node.js 24 or newer](https://nodejs.org/), then run the packaging tool through `npx @ffcafe/mojito-package`. The tool bundles the WASM module it needs, so you don't need to install Rust or a compression tool separately.

If you package often, you can also add it to the project's dev dependencies and call `mojito-package` from the scripts in `package.json`:

```sh
npm install --save-dev @ffcafe/mojito-package
```

### First release: generate and back up the private key

```sh
npx @ffcafe/mojito-package keygen
```

By default, the packaging tool saves the private key as `.mojito-keys/author.jwk` in your user directory and shows where it was saved. If this file already exists, the command fails with an error and doesn't overwrite the existing file, so you can't lose your original private key by running the command one extra time.

After generating it, back up the private key to a safe place right away, such as a password manager or an offline storage device.

You can also specify a different location:

```sh
npx @ffcafe/mojito-package keygen /safe/location/MyPlugin.jwk
```

If this location is inside a git working tree, the packaging tool refuses to save there, because a private key is easy to commit by accident. If you really want to save it there, add `--allow-git` to confirm. Add `--gitignore` as well, and the tool also adds the private key's path to the working tree's `.gitignore`. In general, the default location is fine.

### Every release: package

Build the plugin first, then package the build output:

```sh
npx @ffcafe/mojito-package pack ./dist
```

By default, `pack` uses the private key generated earlier, compresses with LZMA2, and writes a `.lgpkg` file with the same name next to the input directory, which in this example is `./dist.lgpkg`. Packaging again overwrites the previous file.

To use a different private key, or to specify the output file and the compression method, add options:

```sh
npx @ffcafe/mojito-package pack ./dist --key /safe/location/MyPlugin.jwk --output ./MyPlugin-0.1.0.lgpkg --compression lzma2
```

| Option | Effect |
| --- | --- |
| `--key` | The private key file used for signing. Defaults to `~/.mojito-keys/author.jwk`. |
| `--output` | The output `.lgpkg` file. Defaults to a file with the same name next to the input directory. |
| `--compression` | `lzma2` (the default) compresses the files, and `copy` doesn't compress. |

The private key and the output file both have to be outside the input directory. That way, the private key isn't packaged into the plugin, and the previous output isn't packaged into the next result.

We recommend including the version in the output file name, for example `MyPlugin-0.1.0.lgpkg`. Each version then has its own file and download address, and when you later need to send users back to an old version, the old version's file is still available for download.

### Checking the result

Before writing out the file, `pack` fully checks the signature and every file in the package. You can also check an existing `.lgpkg` file at any time:

```sh
npx @ffcafe/mojito-package verify ./MyPlugin-0.1.0.lgpkg
```

Both `pack` and `verify` print one line of JSON. Formatted, its content looks like this:

```json
{
  "metadata": {
    "formatVersion": 1,
    "manifest": { "id": "example.static-catalog", "version": "1.0.0", "category": "feature", "…": "…" },
    "archiveSha256": "19377e84…",
    "archiveSize": 363
  },
  "signer": {
    "publicKey": "1QtddVrm…",
    "fingerprint": "dc26b548c925bcd40586d5376d57e94c53cc62e7d83d5476d55433992b617361"
  },
  "signatureValid": true,
  "files": [
    { "path": "entry.mjs", "size": 30 },
    { "path": "plugin.json", "size": 268 }
  ],
  "size": 1110,
  "sha256": "9981c2e9…"
}
```

- `metadata.manifest` is the signed manifest in the package.
- `signer.fingerprint` is the signer's fingerprint, which is the SHA-256 value of the public key. Packages signed with the same private key always have the same fingerprint.
- `files` lists every file in the package and its size. You can use it to confirm that no file is missing from the build output and that nothing you shouldn't publish got mixed in.
- The outermost `size` and `sha256` are the byte count and SHA-256 value of the whole `.lgpkg` file.
- `metadata.archiveSize` and `metadata.archiveSha256` describe the compressed data inside the package, not the whole file.

When publishing you'll need the manifest, the fingerprint, `size` and `sha256` from this output. See [Publishing and updates](./publishing.md#getting-the-release-entry-details) for details.

## Checking a package in the browser

In the [plugin package workbench](https://thewakingsands.github.io/mojito-plugins/), switch to “校验” (Verify), then drag in a `.lgpkg` file or click “选择插件包” (Choose package). The workbench checks the signature, the signed manifest and all the files in the package, then shows the manifest and the `size` and `sha256` of the whole file. Checking doesn't need the private key, and you can see the signer's fingerprint under “签名与文件”.

## After packaging

After packaging, if you modify or recompress the `.lgpkg` file again, the signature becomes invalid and you need to package again. The body of a `.lgpkg` file is a standard 7z archive, so you can open it with 7-Zip to look at the files inside. Don't use it to modify and save the package, though, as that also invalidates the signature.

If you only upload the same file to a different address, the signature isn't affected and you don't need to package again.

## Limits

A package has to meet the following limits. If a limit is exceeded, both packaging and installation fail:

- The package size can't exceed 256 MiB.
- The total unpacked size can't exceed 256 MiB. The total is the sum of the unpacked sizes of all files in the package, including `plugin.json`. There's no separate limit on the size of a single file.
- There can be at most 4096 files.
- It can't contain symbolic links or file names that would conflict on Windows.

When a page or the background reads a file from the package, LookingGrass unpacks the whole file into memory before returning it; reading part of a file isn't supported. So if your plugin includes a very large data file, every read of it temporarily uses as much memory as the file's size.

## Troubleshooting

| Problem | What to do |
| --- | --- |
| The private key file already exists | Keep using this private key to package. If you really need a new private key, choose a different location to save it. |
| The private key's location is inside a git working tree | Use your user directory instead, or confirm by adding `--allow-git`. |
| `plugin.json` or the entry file is missing from the plugin directory | Build the plugin first, then check that `entry.path` is correct. |
| Packaging succeeds, but LookingGrass reports `Missing field` or `Invalid category` when loading or installing the plugin | Write `"category": "feature"` or `"category": "overlay"` in `plugin.json` by the plugin's main use (see [Category](../reference/manifest.md#category)), raise `version`, and package again. |
| The private key or the output file is inside the plugin directory | Move them outside the plugin directory. |
| The private key file is incomplete, or the public key doesn't match the private key | Use a complete Ed25519 private key JWK backup. |
| The build output contains symbolic links, file names that would conflict on Windows, or exceeds the size limits | Adjust the build output. |
| The workbench can't choose a folder | The current browser doesn't support choosing folders. Drag the directory into the workbench, or switch to Chrome or Edge. |

For details of the package format, see the [package format description](https://github.com/thewakingsands/mojito-plugins/blob/main/crates/package/README.md).

## Summary

- The signature guarantees that the package hasn't been modified since it was signed, and that every update of the plugin comes from the same private key. It can't prove the publisher's identity.
- Generate the private key only once and sign every version with it. Be sure to back it up, and don't put it in a git repository or the plugin directory.
- What you package is the built directory, which needs `plugin.json` and the entry file at its root.
- The information that `pack` and `verify` print is used when publishing. Next, read [Publishing and updates](./publishing.md).
