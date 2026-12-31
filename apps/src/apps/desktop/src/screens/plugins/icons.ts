// 플러그인이 적는 아이콘 이름(lucide). 모르는 이름은 퍼즐 조각으로 그린다.
// 이름을 더하면 플러그인 저장소 scripts/lib.mjs 의 ICONS 에도 더한다.
import {
  Activity, AlarmClock, Archive, Award, Baby, Banknote, Barcode, Bed, Bell, Bike, Book, BookOpen, Bookmark, Bot, Box, Boxes, Briefcase, Brush, Bug,
  Building, Building2, Bus, Cake, Calculator, Calendar, CalendarCheck, CalendarDays, Camera, Car, ChartCandlestick, ChartColumn, ChartLine, ChartPie,
  Check, CheckCheck, CircleCheck, Clapperboard, Clipboard, ClipboardCheck, ClipboardList, Clock, Cloud, Code, Coffee, Coins, Compass, Contact,
  Container, Cpu, CreditCard, Database, Dog, DollarSign, Download, Droplet, Dumbbell, Factory, FileCheck, FileSpreadsheet, FileText, Film, Flag, Flame,
  FlaskConical, Folder, FolderOpen, Footprints, Fuel, Gamepad2, Gauge, Gift, Globe, GraduationCap, Hammer, Hand, HandCoins, Handshake, HardHat,
  Headphones, Headset, Heart, HeartPulse, History, Hotel, House, Image as ImageIcon, Inbox, KeyRound, Landmark, Languages, Laptop, Layers,
  LayoutDashboard, LayoutGrid, Library, Lightbulb, Link as LinkIcon, List, ListChecks, ListTodo, Lock, Mail, Map as MapIcon, MapPin, Medal, Megaphone,
  MessageCircle, MessageSquare, Mic, Monitor, Moon, Mountain, Music, Newspaper, Notebook, NotebookPen, Package, PackageCheck, Palette, PenLine, PenTool,
  Percent, Phone, Pickaxe, PiggyBank, Pill, Pin, Plane, Plug, Podcast, Presentation, Printer, Puzzle, QrCode, Receipt, Recycle, RefreshCw, Repeat,
  Ribbon, Rocket, Route, Ruler, Scale, Scan, Scissors, ScrollText, Search, Send, Server, Settings, Shapes, Shield, ShieldCheck, Ship, Shirt,
  ShoppingBag, ShoppingBasket, ShoppingCart, Smartphone, Smile, Sparkles, Sprout, Star, Stethoscope, StickyNote, Store, Sun, Table2, Tag, Target, Tent,
  Terminal, Thermometer, Ticket, Timer, TrainFront, TrendingUp, Trophy, Truck, Umbrella, University, User, UserCheck, Users, Utensils, Video, Volume2,
  Vote, Wallet, Warehouse, Waves, Wine, Workflow, Wrench, Zap, type LucideIcon,
} from 'lucide-react'

const ICONS: Record<string, LucideIcon> = {
  activity: Activity, 'alarm-clock': AlarmClock, archive: Archive, award: Award, baby: Baby, banknote: Banknote, barcode: Barcode, bed: Bed, bell: Bell,
  bike: Bike, book: Book, 'book-open': BookOpen, bookmark: Bookmark, bot: Bot, box: Box, boxes: Boxes, briefcase: Briefcase, brush: Brush, bug: Bug,
  building: Building, 'building-2': Building2, bus: Bus, cake: Cake, calculator: Calculator, calendar: Calendar, 'calendar-check': CalendarCheck,
  'calendar-days': CalendarDays, camera: Camera, car: Car, chart: ChartCandlestick, 'chart-candlestick': ChartCandlestick, 'chart-column': ChartColumn,
  'chart-line': ChartLine, 'chart-pie': ChartPie, check: Check, 'check-check': CheckCheck, 'circle-check': CircleCheck, clapperboard: Clapperboard,
  clipboard: Clipboard, 'clipboard-check': ClipboardCheck, 'clipboard-list': ClipboardList, clock: Clock, cloud: Cloud, code: Code, coffee: Coffee,
  coins: Coins, compass: Compass, contact: Contact, container: Container, cpu: Cpu, 'credit-card': CreditCard, database: Database, dog: Dog,
  'dollar-sign': DollarSign, download: Download, droplet: Droplet, dumbbell: Dumbbell, factory: Factory, 'file-check': FileCheck,
  'file-spreadsheet': FileSpreadsheet, 'file-text': FileText, film: Film, flag: Flag, flame: Flame, 'flask-conical': FlaskConical, folder: Folder,
  'folder-open': FolderOpen, footprints: Footprints, fuel: Fuel, 'gamepad-2': Gamepad2, gauge: Gauge, gift: Gift, globe: Globe,
  'graduation-cap': GraduationCap, hammer: Hammer, hand: Hand, 'hand-coins': HandCoins, handshake: Handshake, 'hard-hat': HardHat,
  headphones: Headphones, headset: Headset, heart: Heart, 'heart-pulse': HeartPulse, history: History, hotel: Hotel, house: House, image: ImageIcon,
  inbox: Inbox, 'key-round': KeyRound, landmark: Landmark, languages: Languages, laptop: Laptop, layers: Layers, 'layout-dashboard': LayoutDashboard,
  'layout-grid': LayoutGrid, library: Library, lightbulb: Lightbulb, link: LinkIcon, list: List, 'list-checks': ListChecks, 'list-todo': ListTodo,
  lock: Lock, mail: Mail, map: MapIcon, 'map-pin': MapPin, medal: Medal, megaphone: Megaphone, 'message-circle': MessageCircle,
  'message-square': MessageSquare, mic: Mic, monitor: Monitor, moon: Moon, mountain: Mountain, music: Music, newspaper: Newspaper, notebook: Notebook,
  'notebook-pen': NotebookPen, package: Package, 'package-check': PackageCheck, palette: Palette, 'pen-line': PenLine, 'pen-tool': PenTool,
  percent: Percent, phone: Phone, pickaxe: Pickaxe, 'piggy-bank': PiggyBank, pill: Pill, pin: Pin, plane: Plane, plug: Plug, podcast: Podcast,
  presentation: Presentation, printer: Printer, puzzle: Puzzle, 'qr-code': QrCode, receipt: Receipt, recycle: Recycle, 'refresh-cw': RefreshCw,
  repeat: Repeat, ribbon: Ribbon, rocket: Rocket, route: Route, ruler: Ruler, scale: Scale, scan: Scan, scissors: Scissors, 'scroll-text': ScrollText,
  search: Search, send: Send, server: Server, settings: Settings, shapes: Shapes, shield: Shield, 'shield-check': ShieldCheck, ship: Ship, shirt: Shirt,
  'shopping-bag': ShoppingBag, 'shopping-basket': ShoppingBasket, 'shopping-cart': ShoppingCart, smartphone: Smartphone, smile: Smile,
  sparkles: Sparkles, sprout: Sprout, star: Star, stethoscope: Stethoscope, 'sticky-note': StickyNote, store: Store, sun: Sun, table: Table2, tag: Tag,
  target: Target, tent: Tent, terminal: Terminal, thermometer: Thermometer, ticket: Ticket, timer: Timer, 'train-front': TrainFront,
  'trending-up': TrendingUp, trophy: Trophy, truck: Truck, umbrella: Umbrella, university: University, user: User, 'user-check': UserCheck,
  users: Users, utensils: Utensils, video: Video, 'volume-2': Volume2, vote: Vote, wallet: Wallet, warehouse: Warehouse, waves: Waves, wine: Wine,
  workflow: Workflow, wrench: Wrench, zap: Zap,
}

export const iconOf = (name: string | undefined): LucideIcon => ICONS[name ?? ''] ?? Puzzle
