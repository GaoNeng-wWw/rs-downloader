use anyhow::{Context, Result};
use clap::Parser;
use indicatif::{MultiProgress, ProgressBar, ProgressStyle};
use serde::{Deserialize, Serialize};
use std::{
	collections::HashMap,
	fs::{self, File},
	io::{BufReader, BufWriter, Write},
	path::Path,
	sync::{Arc, Mutex},
	thread,
};

#[derive(Debug, Deserialize, Serialize, Clone)]
struct Task {
	name: String,
	path: String,
}

#[derive(Debug, Deserialize, Serialize)]
struct DownloadProgress {
	completed_tasks: Vec<String>,
	failed_tasks: HashMap<String, String>,
}

#[derive(Parser)]
struct Args {
	#[arg(default_value = "tasks.json")]
	tasks_file: String,

	#[arg(short = 'j', long = "jobs", default_value_t = 4)]
	jobs: usize,

	#[arg(long, default_value = "progress.json")]
	progress_file: String,

	#[arg(short = 'o', long = "output", default_value = "./downloads")]
	output_dir: String,

	#[arg(long, default_value = "headers.json")]
	headers_file: String,
}

struct TaskDownloader {
	args: Arc<Args>,
	multi_progress: Arc<MultiProgress>,
	headers: Arc<HashMap<String, String>>,
}

impl TaskDownloader {
	fn new(args: Arc<Args>) -> Result<Self> {
		let headers = Self::load_headers(&args.headers_file)?;

		Ok(Self {
			args,
			multi_progress: Arc::new(MultiProgress::new()),
			headers: Arc::new(headers),
		})
	}

	fn load_headers(path: &str) -> Result<HashMap<String, String>> {
		if Path::new(path).exists() {
			println!("Loading headers from {}", path);
			let file = File::open(path).with_context(|| format!("Failed to open {}", path))?;
			let reader = BufReader::new(file);
			let headers: HashMap<String, String> =
				serde_json::from_reader(reader).with_context(|| format!("Invalid JSON in {}", path))?;
			Ok(headers)
		} else {
			println!("Headers file {} not found, using defaults.", path);
			Ok(HashMap::new())
		}
	}

	fn load_progress(&self) -> Result<DownloadProgress> {
		if Path::new(&self.args.progress_file).exists() {
			let file = File::open(&self.args.progress_file)?;
			let reader = BufReader::new(file);
			Ok(serde_json::from_reader(reader)?)
		} else {
			Ok(DownloadProgress {
				completed_tasks: Vec::new(),
				failed_tasks: HashMap::new(),
			})
		}
	}

	fn save_progress(&self, progress: &DownloadProgress) -> Result<()> {
		let file = File::create(&self.args.progress_file)?;
		let writer = BufWriter::new(file);
		serde_json::to_writer_pretty(writer, progress)?;
		Ok(())
	}

	fn download_single_task(&self, task: &Task, progress_bar: ProgressBar) -> Result<()> {
		let output_path = format!("{}/{}.rar", self.args.output_dir, task.name);

		if let Some(parent) = Path::new(&output_path).parent() {
			fs::create_dir_all(parent)?;
		}

		progress_bar.set_message(format!("Downloading {}", task.name));
		let mut request = ureq::get(&task.path);
		request = request
            .set("Accept", "*/*")
            .set("User-Agent", "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36");
		for (key, value) in self.headers.iter() {
			request = request.set(key, value);
		}
		let response = request
			.call()
			.with_context(|| format!("Failed to send request for: {}", task.name))?;
		if response.status() != 200 {
			return Err(anyhow::anyhow!(
				"HTTP {} for task '{}'",
				response.status(),
				task.name
			));
		}

		let total_size: u64 = response
			.header("Content-Length")
			.and_then(|s| s.parse().ok())
			.unwrap_or(0);

		progress_bar.set_length(total_size);

		let mut file = File::create(&output_path)?;
		let mut reader = response.into_reader();
		let mut buffer = vec![0u8; 8192];
		let mut downloaded: u64 = 0;

		loop {
			let n = std::io::Read::read(&mut reader, &mut buffer)?;
			if n == 0 {
				break;
			}
			file.write_all(&buffer[..n])?;
			downloaded += n as u64;
			progress_bar.set_position(downloaded);
		}

		progress_bar.finish_with_message(format!("✓ {}", task.name));
		Ok(())
	}

	fn run(&self) -> Result<()> {
		let file_content = fs::read_to_string(&self.args.tasks_file)
			.with_context(|| format!("Could not read file: {}", self.args.tasks_file))?;

		let all_tasks: Vec<Task> = serde_json::from_str(&file_content)
			.with_context(|| format!("Invalid JSON in file: {}", self.args.tasks_file))?;

		let mut progress = self.load_progress()?;

		let remaining_tasks: Vec<Task> = all_tasks
			.into_iter()
			.filter(|task| !progress.completed_tasks.contains(&task.name))
			.collect();

		println!(
			"Found {} tasks, {} already completed, {} remaining",
			remaining_tasks.len() + progress.completed_tasks.len(),
			progress.completed_tasks.len(),
			remaining_tasks.len()
		);

		if remaining_tasks.is_empty() {
			println!("All tasks already completed!");
			return Ok(());
		}

		fs::create_dir_all(&self.args.output_dir)?;

		let tasks_queue = Arc::new(Mutex::new(remaining_tasks));
		let results = Arc::new(Mutex::new(Vec::new()));
		let mut handles = vec![];

		for _ in 0..self.args.jobs {
			let tasks_queue = Arc::clone(&tasks_queue);
			let results = Arc::clone(&results);
			let multi_progress = Arc::clone(&self.multi_progress);
			let output_dir = self.args.output_dir.clone();

			let headers = Arc::clone(&self.headers);

			let handle = thread::spawn(move || {
				loop {
					let task = {
						let mut queue = tasks_queue.lock().unwrap();
						if queue.is_empty() {
							break;
						}
						queue.pop()
					};

					if let Some(task) = task {
						let progress_bar = multi_progress.add(
                            ProgressBar::new(0).with_style(
                                ProgressStyle::default_bar()
                                    .template("{spinner:.green} [{elapsed_precise}] [{bar:40.cyan/blue}] {bytes}/{total_bytes} ({eta}) - {msg}")
                                    .unwrap()
                            )
                        );

						let temp_args = Arc::new(Args {
							tasks_file: String::new(),
							jobs: 1,
							progress_file: String::new(),
							output_dir: output_dir.clone(),
							headers_file: String::new(),
						});

						let downloader = TaskDownloader {
							args: temp_args,
							multi_progress: Arc::clone(&multi_progress),
							headers: Arc::clone(&headers),
						};

						let result = downloader.download_single_task(&task, progress_bar);

						let mut res = results.lock().unwrap();
						res.push((task, result));
					}
				}
			});

			handles.push(handle);
		}

		for handle in handles {
			handle.join().unwrap();
		}

		let results = results.lock().unwrap();
		for (task, result) in results.iter() {
			match result {
				Ok(_) => {
					progress.completed_tasks.push(task.name.clone());
					progress.failed_tasks.remove(&task.name);
				}
				Err(e) => {
					eprintln!("Error downloading {}: {}", task.name, e);
					progress
						.failed_tasks
						.insert(task.name.clone(), e.to_string());
				}
			}
		}

		self.save_progress(&progress)?;

		println!(
			"\nDownload completed! {} tasks processed successfully.",
			progress.completed_tasks.len()
		);

		Ok(())
	}
}

fn main() -> Result<()> {
	let args = Arc::new(Args::parse());
	let downloader = TaskDownloader::new(args)?;
	downloader.run()
}
