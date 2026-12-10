// Fills itch.io's "New devlog" page from a post folder (post.html plus its pictures).
// Paste into the browser console on that page, then select every file of the folder.
// It never saves or publishes: check the post, then press Save yourself.
(() => {
  const by = (name) => $(`[name="post[${name}]"]`);
  if (!by('body').length) throw new Error('Open the "New devlog" page first');

  // itch's own uploader, given a file instead of asking for one
  const pickFiles = I.pick_files;
  const withFile = async (file, start) => {
    I.pick_files = () => $.Deferred().resolve([file]).promise();
    try { return await start(); } finally { I.pick_files = pickFiles; }
  };
  const upload = async (file) => {
    const opts = { url: I.root_url('dashboard/upload-image'), thumb_size: 'original' };
    const res = await withFile(file, () => I.upload_image(opts)).catch((e) => ({ errors: e }));
    if (!res?.upload) throw new Error(`itch did not take ${file.name}. ${res?.errors || ''}`);
    return res.upload.thumb_url;
  };
  const setCover = (file) => withFile(file, async () => {
    $('.image_uploader_widget button')[0].click();
    for (let i = 0; i < 120 && !by('cover_image_id').val(); i++) await new Promise((r) => setTimeout(r, 500));
    if (!by('cover_image_id').val()) throw new Error(`${file.name}: cover upload failed`);
  });

  const fill = async (files) => {
    const file = (name) => files.find((f) => f.name === name);
    if (!file('post.html')) throw new Error('post.html is missing, select all files of the folder');
    const post = new DOMParser().parseFromString(await file('post.html').text(), 'text/html');
    const images = [...post.images];
    const missing = images.map((img) => img.getAttribute('src')).filter((src) => !file(src));
    if (missing.length) throw new Error(`missing pictures: ${missing.join(', ')}`);

    by('title').val(post.title).trigger('input').trigger('change');
    $('[name="post[user_classification]"][value="major_update"]').prop('checked', true).trigger('change');
    $('.language_row input.selectize_input')[0]?.selectize?.addItem('en');
    for (const tag of post.querySelector('meta[name=keywords]').content.split(',')) $('input.tags_input')[0]?.selectize?.createItem(tag.trim(), false);

    for (const [i, img] of images.entries()) {
      button.text(`Uploading picture ${i + 1} of ${images.length}...`);
      img.src = await upload(file(img.getAttribute('src')));
    }
    by('body').redactor('code.set', post.body.innerHTML.trim());
    if (file('cover.jpg')) { button.text('Uploading the cover...'); await setCover(file('cover.jpg')); }
    button.text('Done. Check the post, then press Save.');
  };

  const button = $('<button type="button" class="button" style="position:fixed;top:20px;right:20px;z-index:99999">Select the devlog files</button>').appendTo('body');
  const input = $('<input type="file" multiple>').on('change', () => {
    fill([...input[0].files]).catch((e) => { console.error(e); button.text(`Stopped: ${e.message || e}`); });
  });
  button.on('click', () => input[0].click());
  input[0].click();
})();
