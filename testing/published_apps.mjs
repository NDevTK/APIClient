/* Published apps whose front end is built and whose server states its endpoints, each as its own server gives it. testing/apps.mjs reads how much
 * of their API the solver learns, and testing/apps_window.mjs opens them as a person does. */

import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { cpSync, existsSync, mkdirSync, readdirSync, readFileSync, renameSync, rmSync, writeFileSync } from 'node:fs';
import { basename, dirname, join } from 'node:path';

export const die = (said) => { console.error('[apps] ' + said); process.exit(2); };

const METHODS = ['get', 'post', 'put', 'patch', 'delete'];

/* The endpoints of an OpenAPI file in YAML as FastAPI writes it, a path at two spaces, a method at four, and at six what it takes: each as its
 * method, its path and whether it takes a body. */
function ofOpenApi(file) {
  const all = [];
  let path = null;
  for (const line of readFileSync(file, 'utf8').split('\n')) {
    if (/^\S/.test(line)) path = null;
    const at = /^ {2}(\/.*):$/.exec(line);
    if (at) path = at[1];
    const method = /^ {4}([a-z]+):$/.exec(line);
    if (path && method && METHODS.includes(method[1])) all.push([method[1].toUpperCase(), path, false]);
    if (/^ {6}requestBody:$/.test(line)) all.at(-1)[2] = true;
  }
  if (!all.length) die(`${file} states no endpoint`);
  return all;
}

/* The endpoints of a FastAPI program by its decorators: a file's `router`, under the prefix that who includes it gives it. A body is a form or a
 * file among the parameters of the function. */
function ofFastApi(root) {
  const all = [];
  const read = (file, name, prefix) => {
    const text = readFileSync(file, 'utf8');
    const decorated = new RegExp(`^@${name}\\.(${METHODS.join('|')})\\(\\s*(['"])(.*?)\\2`, 'gm');
    for (const of of text.matchAll(decorated)) {
      const takes = /\bdef \w+\(([^]*?)\)(?: ->[^\n]*)?:\n/.exec(text.slice(of.index))?.[1] ?? '';
      all.push([of[1].toUpperCase(), prefix + of[3], /\bform_data\b|\bUploadFile\b|: \w+Form\b/.test(takes)]);
    }
    const included = new RegExp(`^ *${name}\\.include_router\\(\\s*(\\w+?)(?:\\.router|_router)(?:, prefix=(['"])(.*?)\\2)?`, 'gm');
    for (const [, module, , under] of text.matchAll(included)) {
      const places = [join(root, 'routers', `${module}.py`), join(root, 'routers', module, '__init__.py'), join(dirname(file), `${module}.py`)];
      const place = places.find((of) => existsSync(of));
      if (place && place !== file) read(place, 'router', prefix + (under ?? ''));
    }
  };
  read(join(root, 'main.py'), 'app', '');
  if (!all.length) die(`${root} states no endpoint`);
  return all;
}

/* The endpoints of an OpenAPI file in JSON. */
function ofJson(file) {
  const { paths } = JSON.parse(readFileSync(file, 'utf8'));
  return Object.entries(paths).flatMap(([path, of]) => METHODS.filter((method) => of[method]).map((method) => [method.toUpperCase(), path, !!of[method].requestBody]));
}

/* The endpoints of an MLflow server: those of its services, whose descriptors spell the method, the path and the version that it came with, and those
 * that it adds by name. Its front end asks for them under `ajax-api`. */
function ofMlflow(root) {
  const all = new Map();
  const add = (method, path) => all.set(`${method} ${path}`, [method, path, method !== 'GET' && method !== 'DELETE']);
  for (const name of ['service', 'model_registry', 'mlflow_artifacts', 'webhooks']) {
    /* Each is a message of a method, a path and a version, in a literal of Python. */
    const text = readFileSync(join(root, 'protos', `${name}_pb2.py`), 'utf8')
      .replace(/\\(?:x([0-9a-f]{2})|([0-7]{3})|(.))/g, (_, hex, octal, one) => (one ? { n: '\n', r: '\r', t: '\t' }[one] ?? one : String.fromCharCode(hex ? parseInt(hex, 16) : parseInt(octal, 8))));
    const spelled = /(GET|POST|PUT|PATCH|DELETE)\x12[^](\/[\w/{}<>.:=*-]+)\x1a\x04\x08([\x01-\x09])/g;
    for (const [, method, path, version] of text.matchAll(spelled)) {
      add(method, `/ajax-api/${version.charCodeAt(0)}.0${path.replace(/<path:(\w+)>/, '{$1:path}')}`);
    }
  }
  const text = readFileSync(join(root, 'server/handlers.py'), 'utf8') + readFileSync(join(root, 'server/__init__.py'), 'utf8');
  const both = /in _get_paths\(\s*"([^"]+)"(?:, version=(\d))?\)/g;
  for (const [, path, version] of text.matchAll(both)) add(/server-info/.test(path) ? 'GET' : 'POST', `/ajax-api/${version ?? 2}.0${path}`);
  const named = /_get_ajax_path\(\s*"([^"]+)"(?:, version=(\d))?\),\s*\w+,\s*\[([^\]]+)\]/g;
  for (const [, path, version, methods] of text.matchAll(named)) {
    for (const [, method] of methods.matchAll(/"(\w+)"/g)) add(method, `/ajax-api/${version ?? 2}.0${path}`);
  }
  const routed = /@app\.route\(\s*_add_static_prefix\("(\/[^"]+)"\),?(?:\s*methods=\[([^\]]+)\])?/g;
  for (const [, path, methods] of text.matchAll(routed)) {
    for (const [, method] of (methods ?? '"GET"').matchAll(/"(\w+)"/g)) add(method, path.replace(/<(?:\w+:)?(\w+)>/g, '{$1}'));
  }
  add('POST', '/graphql');
  if (all.size < 100) die(`${root} states ${all.size} endpoints`);
  return [...all.values()];
}

/* The endpoints of TensorBoard: the routes of its core, and those of each plugin under the plugin's name. A route states no method, and takes any. */
function ofTensorBoard(root) {
  const all = [];
  for (const name of readdirSync(join(root, 'plugins')).filter((of) => !of.includes('.')).sort()) {
    const file = readdirSync(join(root, 'plugins', name)).find((of) => /_plugin\.py$/.test(of));
    if (!file) continue;
    const text = readFileSync(join(root, 'plugins', name, file), 'utf8');
    const other = (of) => { const at = join(root, 'plugins', name, of); return existsSync(at) ? readFileSync(at, 'utf8') : ''; };
    const called = /^PLUGIN_NAME = "([^"]+)"/m.exec(other('metadata.py') + other('debug_data_provider.py'))?.[1];
    const routes = /def get_plugin_apps\(self\)[^]*?\n {8}\}/.exec(text)?.[0] ?? '';
    for (const [, spelled, constant, handler] of routes.matchAll(/^ {12}(?:"([^"]+)"|([A-Z_]+)): (\S+)/gm)) {
      const route = spelled ?? new RegExp(`^${constant} = "([^"]+)"`, 'm').exec(text)[1];
      if (name === 'core' ? /^\/data\//.test(route) : handler.startsWith('self.')) all.push(['*', name === 'core' ? route : `/data/plugin/${called}${route}`, false]);
    }
  }
  all.push(['*', '/data/plugins_listing', false], ['*', '/data/plugin_entry.html', false]);
  if (all.length < 40) die(`${root} states ${all.length} endpoints`);
  return all;
}

/* Each app: its archives, by their addresses and SHA-256, with the parts of each that are wanted; the site as its server gives it, made in
 * `site` of what they hold; where its page is, if not at the root; its endpoints; which paths are of its API; and, where its scripts put an
 * address together of other parts than a base and a path, how they spell one: the texts, of which the first that is there says where.
 * `open`: what its server answers whoever is not signed in, before all else: without it a front end shows that its server is down, and nobody
 * sees that to whom the server answers. It is part of the measure, so each says where it was taken from. */
export const APPS = {
  'open-webui': {
    archives: [[
      'https://files.pythonhosted.org/packages/06/c0/fdead379a6be2bb2a9b3af4ac1d6486e58af909b8194a9882960750020e8/open_webui-0.14.3-py3-none-any.whl',
      '3ac23e4b582f73fafa2ad3c91a1798ede29821b1531b893c46ed701b0289a2d6',
      ['open_webui/frontend/*', 'open_webui/routers/*', 'open_webui/main.py'],
    ]],
    site: (of, site) => cpSync(join(of, 'open_webui/frontend'), site, { recursive: true }),
    endpoints: (of) => ofFastApi(join(of, 'open_webui')),
    /* `get_app_config` in open_webui/main.py of the archive, for nobody who is signed in, with the defaults of a new instance. */
    open: {
      '/api/config': {
        status: true, name: 'Open WebUI', version: '0.14.3', default_locale: '', i18n: {}, oauth: { providers: {}, auto_redirect: false },
        features: {
          slim: false, auth_sessions: true, tether: false, auth: true, auth_trusted_header: false, enable_signup_password_confirmation: false,
          enable_ldap: false, enable_signup: true, enable_login_form: true, enable_websocket: true,
        },
      },
    },
    api: /^\/(api|ollama|openai|oauth)\//,
  },
  airflow: {
    archives: [[
      'https://files.pythonhosted.org/packages/6f/f1/0e03c01c210bb50296da1d838d5780a2eb2a07e1c2f2bf50533ad6a8b798/apache_airflow_core-3.4.1-py3-none-any.whl',
      '4559a86cb0de1725abbe5edf32c19407ce5fdcf4f2dea262007e65e705ca474f',
      ['airflow/ui/dist/*', 'airflow/api_fastapi/*.yaml'],
    ]],
    /* The page is a template of Jinja2, with the address of the server and what a plugin adds, which is nothing. */
    site: (of, site) => {
      cpSync(join(of, 'airflow/ui/dist'), join(site, 'static'), { recursive: true });
      const page = readFileSync(join(site, 'static/index.html'), 'utf8');
      const said = page.replace(/\{% for[^]*?endfor %\}/, '').replace('{{ backend_server_base_url }}', '/');
      writeFileSync(join(site, 'index.html'), said);
    },
    endpoints: (of) => ['core_api/openapi/v2-rest-api-generated.yaml', 'core_api/openapi/_private_ui.yaml']
      .flatMap((file) => ofOpenApi(join(of, 'airflow/api_fastapi', file))),
    api: /^\/(api|ui)\//,
  },
  /* Vue, with a file for each view; the archives of its app and of its specification are two. */
  directus: {
    archives: [
      ['https://registry.npmjs.org/@directus/app/-/app-19.3.0.tgz', '2fc7892f3c6a3572d4a32d8c20971567c012cb6be6a191fcbe14083092347859'],
      ['https://registry.npmjs.org/@directus/specs/-/specs-16.0.1.tgz', '866c9dfaaf839b4be828ebd3ad7e122d83d61a34199563d7b2049b1a97cce1b4'],
    ],
    page: '/admin/',
    site: (of, site) => {
      cpSync(join(of, 'app-19.3.0/package/dist'), join(site, 'admin'), { recursive: true });
      const page = join(site, 'admin/index.html');
      writeFileSync(page, readFileSync(page, 'utf8').replace('<base />', '<base href="/admin/" />'));
    },
    endpoints: (of) => ofJson(join(of, 'specs-16.0.1/package/dist/openapi.json')),
    /* The archives have no server: the members are those that `hydrate` of the app's store reads from the two, with what a new instance has for
     * each: no name of its own, no other provider than its own, and nobody registers. */
    open: {
      '/server/info': {
        data: {
          project: {
            project_name: 'Directus', project_descriptor: null, project_logo: null, project_color: '#6644FF', default_appearance: 'auto',
            default_theme_light: null, default_theme_dark: null, theme_light_overrides: null, theme_dark_overrides: null, default_language: 'en-US',
            public_foreground: null, public_background: null, public_favicon: null, public_note: null, custom_css: null,
            public_registration: false, public_registration_verify_email: true,
          },
        },
      },
      '/auth?sessionOnly': { data: [], disableDefault: false },
    },
    api: /^\/(?!admin\/)/,
  },
  /* Vue of another making, whose API is a class of the client that its server's description was made into. */
  nocodb: {
    archives: [
      ['https://registry.npmjs.org/nc-lib-gui/-/nc-lib-gui-0.301.3.tgz', '70357247a2fa347a7b4b658d71f65c5067f7a671dffb9eeb10f8fda5848064a6'],
      ['https://registry.npmjs.org/nocodb-sdk/-/nocodb-sdk-0.301.3.tgz', '05463a315f7b44335306b1ea8f0601beee1936ca9a2fcac6d9adeb5a002610be'],
    ],
    page: '/dashboard/',
    site: (of, site) => cpSync(join(of, 'nc-lib-gui-0.301.3/package/lib/dist'), join(site, 'dashboard'), { recursive: true }),
    endpoints: (of) => {
      const text = readFileSync(join(of, 'nocodb-sdk-0.301.3/package/build/module/lib/Api.js'), 'utf8');
      return text.split('@request ').slice(1).map((of) => [...of.match(/^([A-Z]+):(\S+)/).slice(1), /^\s*body:/m.test(of)]);
    },
    /* The archives have no server: the members are those that the front end reads of `appInfo`, as an instance has them whose first user is there. */
    open: {
      '/api/v1/db/meta/nocodb/info': {
        authType: 'jwt', baseHasAdmin: true, firstUser: false, type: 'rest', env: '_noco', googleAuthEnabled: false, githubAuthEnabled: false,
        oidcAuthEnabled: false, oidcProviderName: null, oneClick: false, connectToExternalDB: true, version: '0.301.3', defaultLimit: 25,
        ncMin: false, ncMaxAttachmentsAllowed: 10, ncAttachmentFieldSize: 20971520, ncSiteUrl: 'https://app.test', inviteOnlySignup: false,
      },
    },
    api: /^\/(?!dashboard\/)/,
  },
  /* React, packed by webpack. */
  mlflow: {
    archives: [[
      'https://files.pythonhosted.org/packages/73/3f/d2d8b712b02be6f8dad7c8d8ef943c13c438aa21b3b8c86e8e9089d7d565/mlflow-3.19.0-py3-none-any.whl',
      'd2886a303ba9b3d6c1704fbe20c79b78f3fc0bf1653b4d87cdb0250f5a0a2f71',
      ['mlflow/server/js/build/*', 'mlflow/protos/*', 'mlflow/server/__init__.py', 'mlflow/server/handlers.py'],
    ]],
    site: (of, site) => {
      cpSync(join(of, 'mlflow/server/js/build'), join(site, 'static-files'), { recursive: true });
      cpSync(join(site, 'static-files/index.html'), join(site, 'index.html'));
    },
    endpoints: (of) => ofMlflow(join(of, 'mlflow')),
    /* Its users and roles are a plugin's, and its assistant is a server of its own. */
    api: /^\/(ajax-api\/\d\.0\/(?!mlflow\/(users|roles|assistant|skills)\b)|graphql|get-artifact|model-versions|version|health)\b/,
  },
  /* Angular beside Polymer, in one script. */
  tensorboard: {
    archives: [[
      'https://files.pythonhosted.org/packages/f5/f7/65a91a8844ff818e5020cc6399264c8892c776d8f5a66aa5801bda960c6c/tensorboard-2.22.0-py3-none-any.whl',
      'ae3fd7746625789a96376b9b64118d2746f5fefe608d09b87f1f0df9a0886f34',
      ['tensorboard/webfiles.zip', 'tensorboard/plugins/*'],
    ]],
    site: (of, site) => {
      if (spawnSync('unzip', ['-q', join(of, 'tensorboard/webfiles.zip'), '-d', site], { stdio: 'inherit' }).status !== 0) die('its files were not unpacked');
    },
    endpoints: (of) => ofTensorBoard(join(of, 'tensorboard')),
    api: /^\/data\//,
    spells: (path) => {
      const [, plugin, route] = /^\/data\/plugin\/([^/]+)(\/.*)$/.exec(path) ?? [];
      return plugin ? [`"${plugin}","${route}"`, path.slice(1), `"${route}"`] : [path.slice(1)];
    },
  },
};

export function filesOf(dir) {
  return readdirSync(dir, { recursive: true, withFileTypes: true })
    .filter((of) => of.isFile()).map((of) => join(of.parentPath, of.name));
}

/* The app's directory, with `site` and `archive` in it, made once. An archive that names parts is unpacked to those alone. Throws where it cannot be made. */
export function prepared(name, dir, app = APPS[name]) {
  const own = join(dir, name);
  if (existsSync(join(own, 'site'))) return own;
  const fresh = join(dir, `${name}.new`);
  rmSync(fresh, { recursive: true, force: true });
  mkdirSync(join(fresh, 'archive'), { recursive: true });
  for (const [address, sha256, parts = []] of app.archives) {
    const file = join(fresh, basename(address));
    const curl = spawnSync('curl', ['-sSfL', '--retry', '3', '-o', file, address], { stdio: 'inherit' });
    if (curl.status !== 0) throw new Error(`${address} did not come`);
    const digest = createHash('sha256').update(readFileSync(file)).digest('hex');
    if (digest !== sha256) throw new Error(`${address} has the SHA-256 ${digest}, and not ${sha256}`);
    /* npm calls the directory in each of its archives the same, so each has one of its own. */
    const into = join(fresh, 'archive', file.endsWith('.tgz') ? basename(file, '.tgz') : '');
    mkdirSync(into, { recursive: true });
    const [program, given] = /\.(tgz|tar\.gz|gem)$/.test(file)
      /* An archive may have directories that nobody may write to or look into, which only root passes over. */
      ? ['tar', ['-xf', file, '--delay-directory-restore', '-C', into, ...(parts.length ? ['--wildcards', ...parts] : [])]]
      : ['unzip', ['-q', file, ...parts, '-d', into]];
    if (spawnSync(program, given, { stdio: 'inherit' }).status !== 0) throw new Error(`${file} was not unpacked`);
    spawnSync('chmod', ['-R', 'u+rwX', into], { stdio: 'inherit' });
    rmSync(file);
  }
  app.site(join(fresh, 'archive'), join(fresh, 'site'));
  renameSync(fresh, own);
  return own;
}
