-- 各门派接引弟子脚本　丐帮
-- By: Dan_Deng(2003-10-27)
-- Update: Dan_Deng(2004-05-25) 体服技能全开修改（调用外部文件方式）
Include("\\script\\task\\newtask\\newtask_head.lua")
Include("\\script\\task\\newtask\\education\\knowmagic.lua")
Include("\\script\\global\\skills_table.lua")
Include("\\script\\global\\map_helper.lua")
Include( "\\script\\missions\\freshman_match\\head.lua" )
npc_name = "Đệ tử 3 túi Cái Bang "

function default_talk()
	player_Faction = GetFaction()
	Uworld1000 = nt_getTask(1000)
	if (( Uworld1000 == 240 ) or ( Uworld1000 == 250 )) and ( GetLastFactionNumber() == 6 ) then
			nt_setTask(1000,250)
			Talk(1,"Uworld1000_jiaoyugaibang","Ngươi đã là đệ tử của bổn giáo, không cần đi nữa, có thể trực tiếp gặp Long Ngũ nói chuyện.")
	elseif (player_Faction == "cuiyan") then
		Talk(1,"","Từ lâu nghe tiếng các cô nương Thúy Yên đẹp như tiên nữ, vị cô nương này cho ăn mày ta ít tiền uống rượu được chăng?")
	elseif (player_Faction == "emei") then				
		Talk(1,"","Kẻ ăn mày này vốn từ lâu ngưỡng mộ Nga My kiếm thuật. Hôm nay được gặp nữ hiệp đây, thật thỏa lòng mong ước!")
	elseif (player_Faction == "tangmen") then
		Talk(1,"","ám khí Đường môn khiến nhiều kẻ vừa nghe danh đã biến sắc. Đao pháp của quý môn cũng lợi hại không kém!")
	elseif (player_Faction == "wudu") then
		Talk(1,"","Xưa nay Tà chính phân minh, bọn tiểu nhân dùng độc như các ngươi cũng dám khoe danh ư?")
	elseif (player_Faction == "tianwang") then
		Talk(1,"","Bổn bang và quý bang hợp thành Thiên hạ lưỡng đại phái, chúng ta nên giúp đỡ nhau nhiều hơn để thống lĩnh võ lâm! Ha! Ha! Ha!")
	elseif (player_Faction == "shaolin") then
		Talk(1,"","Quý phái vì sự tồn vong của Võ lâm Trung nguyên, dám đương đầu với Kim quốc hùng mạnh! Kẻ ăn mày này muôn phần bội phục")
	elseif (player_Faction == "wudang") then
		Talk(1,"","Võ Đang hiệp khách lừng danh thiên hạ, xứng là Danh môn chính phái! Xin cho kẻ ăn mày này gửi lời hỏi thăm đến Đạo Nhất Chân Nhân và các vị Đạo trưởng!")
	elseif (player_Faction == "kunlun") then
		Talk(1,"","Thì ra là đệ tử của Côn Lôn phái. Thảo nào cốt cách bất phàm! Rõ mặt anh tài!")
	elseif (player_Faction == "tianren") then
		Talk(1,"","Mặc dù quý phái là chủ, nhưng Cái bang và Thiên Nhẫn xưa nay vốn không đội trời chung. Chúng ta không cần phải nhiều lời. Hẹn gặp nhau trên sa trường!")
	elseif (player_Faction == "gaibang") then				-- 本门
		Say("Có lời gì muốn nói với bang chủ không? Hay muốn ta đưa về Tổng đàn?",4,"Xin đưa tại hạ về Tổng đàn!/return_yes","Tìm hiểu khu vực luyện công/map_help","Tìm hiểu võ nghệ bổn môn/skill_help","Xin chuyển dùm lời hỏi thăm sư phụ /no")
	elseif (nt_getTask(75) == 255) then		-- 学了野球拳的，不允许再入门派
		Talk(1,"","Tự học khổ luyện! Tiền đồ rất sáng lạn! Tại hạ vô cùng bội phục!")
	else						-- 只要不属于10个门派，不再单独检测“无门派”
		UTask_gb = nt_getTask(8)
--		if (GetSeries() == 3) and (GetCamp() == 4) and (GetLevel() >= 50) and (UTask_gb < 5*256) and (nt_getTask(4) == 70*256) then		-- 转门派任务启动
--			Say("丐帮三袋弟子：身为大宋儿女，却认贼作父为天忍效力，你羞也不羞？还不快弃暗投明用实际行动来证明你拳拳赤子心？",2,"是，请给我机会加入丐帮为大宋出力/defection_get","没兴趣/defection_no")
		if ((UTask_gb > 5*256) and (UTask_gb < 10*256)) then		-- 入门任务中
			Talk(1,"","Đại hiệp hiện đang thực hiện nhiệm vụ nhập môn ở Dương Châu, không nên kéo dài quá lâu như vậy!")
		elseif (UTask_gb >= 70*256) and (player_Faction ~= "gaibang") then					--已经出师
			Say("Đã lâu không gặp! Mọi người đều rất mong nhớ! Đại hiệp dạo này có khỏe không?",3,"Tìm hiểu sở trường luyện công/map_help","Tìm hiểu võ nghệ bổn môn/skill_help","Kết thúc đối thoại/no")
		else
			Talk(1,"enroll_select","Bổn bang đã có danh xưng Thiên hạ đệ nhất bang, danh chấn giang hồ.Nhân tài ngọa Hổ tàng Long, thời nào cũng có ")
		end
	end
end;

function defection_get()
	Talk(1,"","Nếu đã có ý hối cải, hãy đến gặp Hoàng Nhan Hùng Liệt để xin ly giáo, sau đó đến diện kiến Bang chủ Hà Nhân Ngã để xin nhập môn")
	nt_setTask(8,5*256+10)
	Msg2Player("Nếu muốn gia nhập Cái bang, hãy đến gặp Hoàn Nhan Hùng Liệt để xin ly giáo, sau đó đến diện kiến Bang chủ Hà Nhân Ngã để xin nhập môn")
	AddNote("Nếu muốn gia nhập Cái bang, hãy đến gặp Hoàn Nhan Hùng Liệt để xin ly giáo, sau đó đến diện kiến Bang chủ Hà Nhân Ngã để xin nhập môn")
end

function defection_no()
	Talk(1,"","Xưa nay Thành vương bại khấu, còn nói gì đến chuyện đúng sai?! Cái bang có loại đệ tử cố chấp như ngươi, sớm muộn gì cũng thân bại danh liệt!")
end

function enroll_select()
	UTask_gb = nt_getTask(8)
	UTask_tr = nt_getTask(4)
	if ((UTask_tr > 5*256) and (UTask_tr < 10*256)) then		-- 已接了天忍入门任务
		Talk(1,"","Cái Bang và Thiên Nhẫn xưa nay vốn không đội trời chung! Nếu ngươi đã quyết tâm gia nhập Thiên Nhẫn, ta không còn gì để nói!")
	elseif (GetSeries() == 3) and (GetCamp() == 0) and (UTask_tr < 5*256) and (UTask_gb < 5*256) then		--火系、未入天忍丐帮
		if (GetLevel() >= 10) then						--等级达到十级
			Say("Có hứng thú gia nhập Cái bang không? Mọi người có cơm cùng ăn, có rượu cùng uống!", 3, "Gia Nhập Cái bang/go", "Để ta suy nghĩ kỹ lại xem/no","Tìm hiểu tinh hoa võ nghệ các môn phái/Uworld1000_knowmagic")
		else
			Talk(1,"","Căn bản của ngươi còn kém lắm! Hãy đi luyện tập thêm, bao giờ đến cấp 10 lại đến tìm ta!")
		end
	end		-- 不是火系的就不再多说话了。
end;

function go()
	Uworld1000 = nt_getTask(1000)
	if ( Uworld1000 == 240 ) or ( Uworld1000 == 250 ) then
		nt_setTask(1000,260)
	end
	SetRevPos(115,53)		  			--等待提供重生点
	nt_setTask(8, 10*256)				-- 直接入门
	SetFaction("gaibang")       			--玩家加入门派
	SetCamp(1)
	SetCurCamp(1)
	SetRank(37)
	nt_setTask(137,68)
	SetLastFactionNumber(6)
-- 直接处理流程
--	nt_setTask(8,80*256)
--	SetRank(78)
--	Msg2Player("欢迎你加入丐帮，测试中直接学会本门所有技能。")
	add_gb(GetLevel())			-- 调用skills_table.lua中的函数，参数为学到多少级技能。
-- 结束
	Msg2Player("Hoan nghênh bạn gia nhập Cái bang, trở thành Đệ tử không túi! Học được Kiến Nhân Thần Thủ, Diên Môn Thác Bát")
	AddNote("Gia nhập Cái bang, trở thành Đệ tử không túi.")
	Msg2Faction("gaibang",GetName().."Từ hôm nay gia nhập Cái bang! Xin bái kiến các vị sư huynh sư tỷ! Mong các vị quan tâm chỉ giáo!",GetName())
---off--	NewWorld(115, 1501, 3672)			--把玩家传送到门派入口

end;

function return_yes()
	NewWorld(115, 1501, 3672)			--把玩家传送到门派入口
end;

function gb_check_yes()			-- 按技能确定任务变量的检查。。。尚未相应更新
	if (GetSeries() ~= 2) then
		Talk(1,"","Ngũ hành của ngươi khác hệ Hỏa với bọn ta!  Đến đây làm gì? Hãy lên diễn đàn học hỏi đi!")
	elseif (HaveMagic(91) >= 0) then		-- 做完了50级任务,佛光普照
		nt_setTask(1,60*256)
		Talk(1,"","Ta đã phục hồi lại trạng thái nhiệm vụ của ngươi! Bây giờ ngươi có thể đi nhận nhiệm vụ xuất sư ")
	elseif (HaveMagic(88) >= 0) then		-- 做完了40级任务,不灭不绝
		nt_setTask(1,50*256)
		Talk(1,"","Ta đã chỉnh lý lại trạng thái nhiệm vụ của ngươi. Ngươi đã hoàn thành nhiệm vụ cấp 40.")
	elseif (HaveMagic(85) >= 0) then		-- 做完了30级任务,一叶知秋
		nt_setTask(1,40*256)
		Talk(1,"","Ta đã chỉnh lý lại trạng thái nhiệm vụ của ngươi. Ngươi đã hoàn thành nhiệm vụ cấp 30.")
	elseif (HaveMagic(82) >= 0) then		-- 做完了20级任务,四象同归
		nt_setTask(1,30*256)
		Talk(1,"","Ta đã chỉnh lý lại trạng thái nhiệm vụ của ngươi. Ngươi đã hoàn thành nhiệm vụ cấp 20.")
	elseif (HaveMagic(77) >= 0) then		-- 做完了10级任务,峨眉剑法
		nt_setTask(1,20*256)
		Talk(1,"","Ta đã chỉnh lý lại trạng thái nhiệm vụ của ngươi. Ngươi đã hoàn thành nhiệm vụ cấp 10.")
	else
		nt_setTask(1,10*256)
		Talk(1,"","Ta đã chỉnh lý lại trạng thái nhiệm vụ của ngươi. Ngươi đã có thể nhận nhiệm vụ cấp 10.")
	end
end;

function gb_check_no()
	Say("Có lời gì muốn nói với bang chủ không? Hay muốn ta đưa về Tổng đàn?",2,"Xin đưa tại hạ về Tổng đàn!/return_yes","Xin chuyển dùm lời hỏi thăm sư phụ /no")
end

function Uworld1000_jiaoyugaibang()
	nt_setTask(1000,260)
	Msg2Player("Ngươi đã là đệ tử của bổn bang, không cần đi nữa, có thể trực tiếp gặp Long Ngũ nói chuyện.")
end

function no()
end;
