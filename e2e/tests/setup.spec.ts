import { subscriptionVisibility } from './flows/subscription';
import { remote } from './flows/remote';
import { test } from './fixtures';
import { installation } from './flows/installation';
import { editor } from './flows/editor';
import { publicContent } from './flows/publicContent';
import { sections } from './flows/sections';
import { fullRestore, webhookAndRestore } from './flows/webhookAndRestore';
import { contentManagement } from './flows/contentManagement';
import { moderationAndMedia } from './flows/moderationAndMedia';
import { integrations } from './flows/integrations';
import { maintenance } from './flows/maintenance';
import { preferences } from './flows/preferences';
import { reader } from './flows/reader';

// Later flows use data created during setup, editing and publishing.
test.describe.serial('Colophon Full Acceptance Flow', () => {
  installation();
  editor();
  publicContent();
  sections();
  webhookAndRestore();
  contentManagement();
  moderationAndMedia();
  integrations();
  remote();
  maintenance();
  preferences();
  reader();
  subscriptionVisibility();
  fullRestore();
});
