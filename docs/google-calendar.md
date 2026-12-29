# Google Calendar, step by step

Smooth Remaster can keep its agenda in step with Google Calendar. Google asks for a key for that, and **everyone makes a key of their own**. None comes with the program, and yours never leaves your PC. It is free, takes a few minutes, and you do it once.

The same steps are in the program: *Settings → Weather and accounts → Set up Google Calendar*. Each has a button that opens the right page.

1. **Create a project.** Open [New project](https://console.cloud.google.com/projectcreate), sign in with the Google account whose calendar you want, type any name, such as `My agenda`, and press *Create*.
2. **Turn on the calendar.** Open [Google Calendar API](https://console.cloud.google.com/apis/library/calendar-json.googleapis.com). Check that your project is the one chosen at the top of the page, then press *Enable*.
3. **Say who will use it.** Open [Branding](https://console.cloud.google.com/auth/branding) and press *Get started*. Type a name and choose your e-mail, choose *External*, type your e-mail again, accept the policy and press *Create*.
4. **Publish it.** Open [Audience](https://console.cloud.google.com/auth/audience) and press *Publish app*. Nobody else sees it. While it is in testing, Google ends the access after seven days.
5. **Create the key.** Open [Clients](https://console.cloud.google.com/auth/clients) and press *Create client*. As the type choose *Desktop app*, press *Create*, and then *Download JSON*. Leave the file in your downloads folder, with the name it has.
6. **Connect.** Back in Smooth Remaster, press *Connect* in step 6. It takes the file from your downloads and opens the browser. Choose your account and say yes.

Google will say that it *hasn't verified this app*. The app it means is the project you have just made. Press *Advanced*, and then *Go to (the name you typed)*.

## Good to know

- What you add to the agenda goes to your main calendar. The calendars you have ticked in Google Calendar show up in Smooth Remaster.
- Events are checked about every five minutes, and when you open the home panel.
- Only events made in Smooth Remaster can be deleted from it.
- The key is `google.json` in `%LOCALAPPDATA%\Smooth Remaster`. The access you gave is next to it in `google.bin`, encrypted by Windows for your user. Once you are connected you can delete the file in your downloads. Do not share it.
- *Disconnect* throws the access away on this PC. To take it back at Google too, open the [connections of your account](https://myaccount.google.com/connections).

## When something goes wrong

| What it says | What to do |
| --- | --- |
| No key from Google in your downloads yet | Repeat step 5. The file is called `client_secret_….json`. |
| Turn on the Google Calendar API in your Google project | Repeat step 2, with the right project chosen at the top. It may take a few minutes to work. |
| Google asks you to connect again | Press *Connect*. If it happens every week, step 4 is missing. |
| Access was not given | Press *Connect* again, and leave all the boxes ticked. |
