import { resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

export function releasePlatforms(version) {
  if (!/^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$/.test(version)) throw new Error('Invalid release version');

  const prefix = `Jajan_${version}_`;
  function mac(runner, target, asset, dmgArch) {
    return {
      runner, target, asset, bundles: 'app,dmg',
      installer: `${prefix}${dmgArch}.dmg`,
      archive: `${prefix}${asset}.app.tar.gz`,
    };
  }

  const windowsInstaller = `${prefix}x64-setup.exe`;
  return [
    mac('macos-15', 'aarch64-apple-darwin', 'darwin-aarch64', 'aarch64'),
    mac('macos-15-intel', 'x86_64-apple-darwin', 'darwin-x86_64', 'x64'),
    {
      runner: 'windows-2022', target: 'x86_64-pc-windows-msvc', asset: 'windows-x86_64',
      bundles: 'nsis', installer: windowsInstaller, archive: windowsInstaller,
    },
  ].map(platform => ({
    ...platform,
    signature: `${platform.archive}.sig`,
    publicKey: `${platform.asset}.pub`,
  }));
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  console.log(JSON.stringify({ include: releasePlatforms(process.argv[2]) }));
}
